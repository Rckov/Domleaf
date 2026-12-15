use crate::runtime::operation::{Completion, OperationResult};
use crate::{CallError, EngineStringView, call, string_view};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak, mpsc};

pub(crate) fn io_error(error: std::io::Error) -> CallError {
    use std::io::ErrorKind::*;
    let status = match error.kind() {
        NotFound => crate::DOMLEAF_STATUS_NOT_FOUND,
        AlreadyExists => crate::DOMLEAF_STATUS_ALREADY_EXISTS,
        PermissionDenied => crate::DOMLEAF_STATUS_ACCESS_DENIED,
        _ => crate::DOMLEAF_STATUS_IO_FAILURE,
    };
    CallError {
        native_code: error.raw_os_error().map(i64::from),
        status,
        message: error.to_string(),
    }
}

/// Opaque sequential stream that can outlive the application.
pub struct Stream {
    queue: Arc<Queue>,
    write: bool,
    completions: mpsc::Sender<(Callbacks, u64, Outcome)>,
}

/// Caller-owned handle to a pending or completed stream operation.
pub struct IoOperation {
    queue: Weak<Queue>,
    id: u64,
    cancel: AtomicBool,
}
struct Queue {
    state: Mutex<State>,
    changed: Condvar,
}
struct State {
    next: u64,
    closed: bool,
    finished: bool,
    active: Option<Arc<IoOperation>>,
    jobs: VecDeque<Job>,
    worker: Option<std::thread::JoinHandle<()>>,
    close_waiters: Vec<Callbacks>,
}
impl State {
    fn cancel(&self, op: &IoOperation) {
        #[cfg(not(windows))]
        op.cancel.store(true, Ordering::Release);
        #[cfg(windows)]
        let already_requested = op.cancel.swap(true, Ordering::AcqRel);
        #[cfg(windows)]
        if self.interrupt_and_needs_retry(op.id) && !already_requested {
            // The worker can be between the cancellation check and the OS call.
            // Never interrupt a later job on the same thread.
            let queue = op.queue.clone();
            let id = op.id;
            let _ = std::thread::Builder::new()
                .name("Domleaf I/O cancellation".into())
                .spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        let Some(queue) = queue.upgrade() else { break };
                        let state = queue.state.lock().unwrap_or_else(PoisonError::into_inner);
                        if !state.interrupt_and_needs_retry(id) {
                            break;
                        }
                    }
                });
        }
    }

    #[cfg(windows)]
    fn interrupt_and_needs_retry(&self, id: u64) -> bool {
        const ERROR_NOT_FOUND: i32 = 1168;
        self.active.as_ref().is_some_and(|active| active.id == id)
            && self.worker.as_ref().is_some_and(|worker| {
                crate::platform::windows::cancel_io(worker)
                    .is_err_and(|error| error.raw_os_error() == Some(ERROR_NOT_FOUND))
            })
    }
}

struct Job {
    work: Work,
    control: Arc<IoOperation>,
    reply: Reply,
}
enum Work {
    Read(usize),
    Write(Vec<u8>),
    Flush,
}
enum Reply {
    Sync(mpsc::Sender<Outcome>),
    Async(Callbacks),
}
enum Outcome {
    Data(Vec<u8>),
    Done,
    Canceled,
    Error(CallError),
}
struct Callbacks(Completion);
// The caller transfers this context to the independent completion executor.
unsafe impl Send for Callbacks {}
impl Callbacks {
    fn checked(callbacks: Completion) -> Result<Self, CallError> {
        if callbacks.complete.is_none() || callbacks.release.is_none() {
            return Err(CallError::invalid("Incomplete stream callbacks."));
        }
        Ok(Self(callbacks))
    }
    fn deliver(self, id: u64, result: Outcome) {
        let bytes;
        let (outcome, reason, error, message, value) = match &result {
            Outcome::Done => (1, 0, 0, "", std::ptr::null()),
            Outcome::Data(data) => {
                bytes = EngineStringView {
                    data: data.as_ptr(),
                    length: data.len(),
                };
                (1, 0, 0, "", std::ptr::from_ref(&bytes).cast())
            }
            Outcome::Canceled => (2, 1, 0, "", std::ptr::null()),
            Outcome::Error(e) => (3, 0, e.status, e.message.as_str(), std::ptr::null()),
        };
        let native = match &result {
            Outcome::Error(error) => error.native_code,
            _ => None,
        };
        let payload = OperationResult {
            outcome,
            reason,
            error,
            message: string_view(message),
            value,
            native_error: native.unwrap_or_default(),
            has_native_error: u8::from(native.is_some()),
        };
        unsafe {
            self.0.complete.unwrap()(self.0.context, id, &payload);
            self.0.release.unwrap()(self.0.context);
        }
    }
}
impl Stream {
    pub(crate) fn new(
        mut file: File,
        write: bool,
        grant: Arc<std::path::PathBuf>,
    ) -> Result<Arc<Self>, CallError> {
        let queue = Arc::new(Queue {
            state: Mutex::new(State {
                next: 0,
                closed: false,
                finished: false,
                active: None,
                jobs: VecDeque::new(),
                worker: None,
                close_waiters: Vec::new(),
            }),
            changed: Condvar::new(),
        });
        let worker_queue = queue.clone();
        let (send, receive) = mpsc::channel::<(Callbacks, u64, Outcome)>();
        let completions = send.clone();
        std::thread::Builder::new()
            .name("Domleaf stream callbacks".into())
            .spawn(move || {
                for (callbacks, id, result) in receive {
                    callbacks.deliver(id, result);
                }
            })
            .map_err(io_error)?;
        let worker = std::thread::Builder::new()
            .name("Domleaf stream I/O".into())
            .spawn(move || {
                loop {
                    let job = {
                        let state = worker_queue
                            .state
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        let mut state = worker_queue
                            .changed
                            .wait_while(state, |state| !state.closed && state.jobs.is_empty())
                            .unwrap_or_else(PoisonError::into_inner);
                        let Some(job) = state.jobs.pop_front() else {
                            break;
                        };
                        state.active = Some(job.control.clone());
                        job
                    };
                    let mut result = execute(&mut file, job.work, &job.control);
                    {
                        let mut state = worker_queue
                            .state
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        if job.control.cancel.load(Ordering::Acquire) {
                            result = Outcome::Canceled;
                        }
                        state.active = None;
                    }
                    match job.reply {
                        Reply::Sync(reply) => {
                            let _ = reply.send(result);
                        }
                        Reply::Async(callbacks) => {
                            let _ = send.send((callbacks, job.control.id, result));
                        }
                    }
                }
                drop(file);
                drop(grant);
                let waiters = {
                    let mut state = worker_queue
                        .state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    state.finished = true;
                    std::mem::take(&mut state.close_waiters)
                };
                for callback in waiters {
                    let _ = send.send((callback, 0, Outcome::Done));
                }
            })
            .map_err(io_error)?;
        queue
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .worker = Some(worker);
        Ok(Arc::new(Self {
            queue,
            write,
            completions,
        }))
    }

    fn submit(&self, work: Work, reply: Reply) -> Result<Arc<IoOperation>, CallError> {
        let mut state = self
            .queue
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if state.closed {
            return Err(CallError {
                native_code: None,
                status: crate::DOMLEAF_STATUS_DISPOSED,
                message: "Stream closed.".into(),
            });
        }
        if matches!(&work, Work::Read(_)) && self.write
            || matches!(&work, Work::Write(_)) && !self.write
        {
            return Err(CallError {
                native_code: None,
                status: crate::DOMLEAF_STATUS_UNSUPPORTED,
                message: "Invalid stream direction.".into(),
            });
        }
        state.next = state
            .next
            .checked_add(1)
            .ok_or_else(|| CallError::failure("Stream operation IDs exhausted.".into()))?;
        let op = Arc::new(IoOperation {
            queue: Arc::downgrade(&self.queue),
            id: state.next,
            cancel: AtomicBool::new(false),
        });
        state.jobs.push_back(Job {
            work,
            control: op.clone(),
            reply,
        });
        self.queue.changed.notify_one();
        Ok(op)
    }

    fn close(&self, callback: Option<Callbacks>) {
        let mut state = self
            .queue
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.closed = true;
        if let Some(active) = &state.active {
            state.cancel(active);
        }
        for job in &state.jobs {
            job.control.cancel.store(true, Ordering::Release);
        }
        if let Some(callback) = callback {
            if state.finished {
                drop(state);
                let _ = self.completions.send((callback, 0, Outcome::Done));
                return;
            }
            state.close_waiters.push(callback);
        }
        self.queue.changed.notify_one();
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.close(None);
    }
}

fn execute(file: &mut File, work: Work, control: &IoOperation) -> Outcome {
    if control.cancel.load(Ordering::Acquire) {
        return Outcome::Canceled;
    }
    let result = match work {
        Work::Read(count) => {
            let mut data = Vec::new();
            if data.try_reserve_exact(count).is_err() {
                return Outcome::Error(CallError::failure("Read buffer allocation failed.".into()));
            }
            data.resize(count, 0);
            if control.cancel.load(Ordering::Acquire) {
                return Outcome::Canceled;
            }
            file.read(&mut data).map(|n| {
                data.truncate(n);
                Outcome::Data(data)
            })
        }
        Work::Write(data) => {
            let mut remaining = &data[..];
            while !remaining.is_empty() {
                if control.cancel.load(Ordering::Acquire) {
                    return Outcome::Canceled;
                }
                let chunk = &remaining[..remaining.len().min(64 * 1024)];
                match file.write(chunk) {
                    Ok(0) => return Outcome::Error(io_error(std::io::ErrorKind::WriteZero.into())),
                    Ok(n) => remaining = &remaining[n..],
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Outcome::Error(io_error(e)),
                }
            }
            Ok(Outcome::Done)
        }
        Work::Flush => file.flush().map(|()| Outcome::Done),
    };
    result.unwrap_or_else(|e| Outcome::Error(io_error(e)))
}

unsafe fn work(kind: u32, bytes: *const u8, length: usize) -> Result<Work, CallError> {
    if length > isize::MAX as usize {
        return Err(CallError::invalid("Stream range is too large."));
    }
    match kind {
        1 => Ok(Work::Read(length)),
        2 => Ok(Work::Write(
            unsafe { crate::read_slice(bytes, length) }?.to_vec(),
        )),
        3 if length == 0 => Ok(Work::Flush),
        _ => Err(CallError::invalid("Invalid stream request.")),
    }
}

/// Acquires an additional reference to an engine-independent stream.
///
/// # Safety
/// The stream must be live. The caller owns each retained reference until release.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_retain(stream: *const Stream) {
    if !stream.is_null() {
        unsafe {
            Arc::increment_strong_count(stream);
        }
    }
}

/// Releases one stream reference.
///
/// # Safety
/// Releases one owning reference. The last release requests cancellation without waiting for I/O.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_release(stream: *const Stream) {
    if !stream.is_null() {
        unsafe {
            Arc::decrement_strong_count(stream);
        }
    }
}

/// Performs a sequential read, write or flush on the calling thread.
///
/// # Safety
/// Read/write buffers are borrowed until return. Reads copy only a winning result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_io(
    stream: *const Stream,
    kind: u32,
    data: *mut u8,
    length: usize,
    count: *mut usize,
) -> u32 {
    call(|| {
        let stream =
            unsafe { stream.as_ref() }.ok_or_else(|| CallError::invalid("Missing stream."))?;
        if count.is_null() || length != 0 && data.is_null() {
            return Err(CallError::invalid("Missing stream buffer or count."));
        }
        unsafe {
            count.write(0);
        }
        let (tx, rx) = mpsc::channel();
        stream.submit(unsafe { work(kind, data, length) }?, Reply::Sync(tx))?;
        match rx
            .recv()
            .map_err(|_| CallError::failure("Stream worker stopped.".into()))?
        {
            Outcome::Data(bytes) => {
                if !bytes.is_empty() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
                    }
                }
                unsafe {
                    count.write(bytes.len());
                }
                Ok(())
            }
            Outcome::Done => Ok(()),
            Outcome::Canceled => Err(CallError {
                native_code: None,
                status: crate::DOMLEAF_STATUS_DISPOSED,
                message: "Stream I/O canceled.".into(),
            }),
            Outcome::Error(error) => Err(error),
        }
    })
}

/// Queues stream I/O. The I/O executor delivers the result, including the borrowed bytes of a successful read.
///
/// # Safety
/// Async writes copy input. Reads borrow returned byte views only within completion on the I/O executor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_submit(
    stream: *const Stream,
    kind: u32,
    data: *const u8,
    length: usize,
    callbacks: Completion,
    output: *mut *const IoOperation,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing stream operation output."));
        }
        unsafe {
            output.write(std::ptr::null());
        }
        let stream =
            unsafe { stream.as_ref() }.ok_or_else(|| CallError::invalid("Missing stream."))?;
        let op = stream.submit(
            unsafe { work(kind, data, length) }?,
            Reply::Async(Callbacks::checked(callbacks)?),
        )?;
        unsafe {
            output.write(Arc::into_raw(op));
        }
        Ok(())
    })
}

/// Requests cancellation of a stream operation. Completed operations are unaffected.
///
/// # Safety
/// Keep an owning operation reference throughout this any-thread call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_operation_cancel(operation: *const IoOperation) {
    let Some(op) = (unsafe { operation.as_ref() }) else {
        return;
    };
    if let Some(queue) = op.queue.upgrade() {
        let state = queue.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.cancel(op);
    }
}

/// Releases the caller's stream operation handle.
///
/// # Safety
/// Releases one stream operation reference without canceling the work.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_operation_release(operation: *const IoOperation) {
    if !operation.is_null() {
        unsafe {
            Arc::decrement_strong_count(operation);
        }
    }
}

/// Reads the identifier of a submitted stream operation.
///
/// # Safety
/// The caller holds a live operation reference throughout this query.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_operation_id(operation: *const IoOperation) -> u64 {
    unsafe { operation.as_ref() }.map_or(0, |op| op.id)
}

/// Closes the stream and optionally notifies the caller when pending work has finished.
///
/// # Safety
/// Closes without blocking. Optional callbacks signal actual OS resource release, independently of the engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_stream_close(
    stream: *const Stream,
    notification: *const Completion,
) -> u32 {
    call(|| {
        let stream =
            unsafe { stream.as_ref() }.ok_or_else(|| CallError::invalid("Missing stream."))?;
        let callback = unsafe { notification.as_ref() }
            .copied()
            .map(Callbacks::checked)
            .transpose()?;
        stream.close(callback);
        Ok(())
    })
}

#[cfg(all(test, windows))]
#[test]
fn blocked_pipe_read_cancels_and_releases_on_the_io_executor() {
    use std::ffi::c_void;
    use std::os::windows::io::FromRawHandle;
    use std::time::{Duration, Instant};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreatePipe(
            reader: *mut *mut c_void,
            writer: *mut *mut c_void,
            security: *const c_void,
            size: u32,
        ) -> i32;
    }
    type Events = mpsc::Sender<(u32, u32, bool, std::thread::ThreadId)>;
    unsafe extern "C" fn complete(context: *mut c_void, _: u64, data: *const OperationResult) {
        let data = unsafe { &*data };
        let sender = unsafe { &*context.cast::<Events>() };
        let _ = sender.send((
            data.outcome,
            data.reason,
            data.value.is_null(),
            std::thread::current().id(),
        ));
    }
    unsafe extern "C" fn release(context: *mut c_void) {
        let sender = unsafe { Box::from_raw(context.cast::<Events>()) };
        let _ = sender.send((0, 0, true, std::thread::current().id()));
    }
    for close in [false, true] {
        let (mut reader, mut writer) = (std::ptr::null_mut(), std::ptr::null_mut());
        assert_ne!(
            unsafe { CreatePipe(&mut reader, &mut writer, std::ptr::null(), 0) },
            0
        );
        let input = unsafe { File::from_raw_handle(reader) };
        let mut output = unsafe { File::from_raw_handle(writer) };
        let grant = Arc::new(std::path::PathBuf::new());
        let released = Arc::downgrade(&grant);
        let stream = Stream::new(input, false, grant).unwrap_or_else(|e| panic!("{}", e.message));
        let (send, events) = mpsc::channel::<(u32, u32, bool, std::thread::ThreadId)>();
        let listener = |sender: Events| Completion {
            context: Box::into_raw(Box::new(sender)).cast(),
            complete: Some(complete),
            release: Some(release),
        };
        let callbacks = listener(send.clone());
        let mut op = std::ptr::null();
        assert_eq!(
            unsafe {
                domleaf_stream_submit(&*stream, 1, std::ptr::null(), 4096, callbacks, &mut op)
            },
            0
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while stream.queue.state.lock().unwrap().active.is_none() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        if close {
            let notification = listener(send);
            assert_eq!(unsafe { domleaf_stream_close(&*stream, &notification) }, 0);
        } else {
            drop(send);
            unsafe {
                domleaf_stream_operation_cancel(op);
            }
        }
        // Closing the writer would unblock a missed cancellation with EOF.
        let (outcome, reason, no_bytes, thread) =
            events.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((outcome, reason, no_bytes), (2, 1, true));
        assert_ne!(thread, std::thread::current().id());
        assert_eq!(
            events.recv_timeout(Duration::from_secs(5)).unwrap(),
            (0, 0, true, thread)
        );
        if close {
            assert_eq!(
                events.recv_timeout(Duration::from_secs(5)).unwrap(),
                (1, 0, true, thread)
            );
            assert!(released.upgrade().is_none());
            assert_eq!(
                events.recv_timeout(Duration::from_secs(5)).unwrap(),
                (0, 0, true, thread)
            );
        } else {
            // A retry for the old request must not interrupt the next operation.
            let (tx, rx) = mpsc::channel();
            stream
                .submit(Work::Read(1), Reply::Sync(tx))
                .unwrap_or_else(|e| panic!("{}", e.message));
            unsafe {
                domleaf_stream_operation_cancel(op);
            }
            output.write_all(b"x").unwrap();
            assert!(
                matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Outcome::Data(data)) if data == b"x")
            );
        }
        unsafe {
            domleaf_stream_operation_cancel(op);
            domleaf_stream_operation_release(op);
        }
        assert_eq!(
            events.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }
}
