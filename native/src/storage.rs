use crate::{CallError, EngineStringView, Shared, call, string_view};
use std::path::PathBuf;
use std::sync::{Arc, Weak};

/// Reference-counted storage grant supplied by a picker.
pub struct Item {
    pub(crate) engine: Weak<Shared>,
    pub(crate) grant: Arc<PathBuf>,
    name: String,
    uri: String,
    path: String,
    pub(crate) folder: bool,
}
impl Item {
    pub(crate) fn selected(
        engine: &Arc<Shared>,
        path: PathBuf,
        folder: bool,
    ) -> Result<Arc<Self>, CallError> {
        let uri = url::Url::from_file_path(&path)
            .map_err(|()| CallError::invalid("The selected path is not absolute."))?;
        let local = path
            .to_str()
            .ok_or_else(|| {
                CallError::failure("The selected path cannot be represented in UTF-8.".into())
            })?
            .to_owned();
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&local)
            .to_owned();
        Ok(Arc::new(Self {
            engine: Arc::downgrade(engine),
            grant: Arc::new(path),
            name,
            uri: uri.into(),
            path: local,
            folder,
        }))
    }
    pub(crate) fn verify(&self, engine: &Arc<Shared>) -> Result<(), CallError> {
        if !Weak::ptr_eq(&self.engine, &Arc::downgrade(engine)) {
            return Err(CallError::invalid(
                "The storage item belongs to another engine.",
            ));
        }
        engine.ensure_active()
    }
}
/// Metadata borrowed from a retained storage grant.
#[repr(C)]
pub struct ItemInfo {
    /// Provider or model name.
    pub name: EngineStringView,

    /// Provider address of the selected item.
    pub uri: EngineStringView,

    /// Optional local filesystem path. An empty view means unavailable.
    pub local_path: EngineStringView,

    /// 1 for a file, 2 for a folder.
    pub kind: u32,
}

/// Acquires an additional reference to a storage item.
///
/// # Safety
/// The item must be live. Each new owning reference must be released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_storage_item_retain(item: *const Item) {
    if !item.is_null() {
        unsafe {
            Arc::increment_strong_count(item);
        }
    }
}

/// Releases one reference to a storage item.
///
/// # Safety
/// Releases one caller-owned reference from any thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_storage_item_release(item: *const Item) {
    if !item.is_null() {
        unsafe {
            Arc::decrement_strong_count(item);
        }
    }
}

/// Reads provider metadata. Views remain valid while the caller retains the item.
///
/// # Safety
/// The output views borrow the item; copy before releasing the caller's reference.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_storage_item_info(
    item: *const Item,
    output: *mut ItemInfo,
) -> u32 {
    call(|| {
        let item =
            unsafe { item.as_ref() }.ok_or_else(|| CallError::invalid("Missing storage item."))?;
        if output.is_null() {
            return Err(CallError::invalid("Missing storage metadata output."));
        }
        unsafe {
            output.write(ItemInfo {
                name: string_view(&item.name),
                uri: string_view(&item.uri),
                local_path: string_view(&item.path),
                kind: if item.folder { 2 } else { 1 },
            });
        }
        Ok(())
    })
}

pub(crate) mod stream;
pub(crate) use stream::Stream;

/// Opens a sequential stream using the item's grant. Cancellation can follow creation or truncation.
///
/// # Safety
/// Submit on the item's engine UI thread. A winning result borrows a Stream during completion;
/// retaining it gives the caller an independent reference. Mode 0 opens for reading, 1 creates
/// exclusively, 2 creates or truncates, and 3 appends. Cancellation does not undo file changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_storage_open(
    engine: *mut crate::Engine,
    item: *const Item,
    mode: u32,
    callbacks: crate::runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe {
            output.write(0);
        }
        let shared = &unsafe { crate::owned(engine) }?.shared;
        shared.ensure_active()?;
        let item =
            unsafe { item.as_ref() }.ok_or_else(|| CallError::invalid("Missing storage file."))?;
        let id = item.submit_open(shared, mode, callbacks)?;
        unsafe {
            output.write(id);
        }
        Ok(())
    })
}

impl Item {
    fn submit_open(
        &self,
        shared: &Arc<Shared>,
        mode: u32,
        callbacks: crate::runtime::operation::Completion,
    ) -> Result<u64, CallError> {
        self.verify(shared)?;
        if self.folder || mode > 3 {
            return Err(CallError::invalid("Invalid file opening mode or item."));
        }
        shared.submit_operation(
            callbacks,
            crate::runtime::operation::Work::OpenStorage {
                grant: self.grant.clone(),
                mode,
            },
        )
    }
}

#[cfg(all(test, windows))]
#[test]
fn pathless_item_reads_through_its_access_grant() {
    use crate::runtime::operation::{Completion, OperationResult, Work};
    use std::ffi::c_void;
    use winit::platform::windows::EventLoopBuilderExtWindows;
    struct ResultSlot {
        stream: *const Stream,
        released: bool,
    }
    unsafe extern "C" fn complete(context: *mut c_void, _: u64, result: *const OperationResult) {
        let stream = unsafe { (*result).value.cast::<Stream>() };
        unsafe {
            stream::domleaf_stream_retain(stream);
            (*context.cast::<ResultSlot>()).stream = stream;
        }
    }
    unsafe extern "C" fn release(context: *mut c_void) {
        unsafe {
            (*context.cast::<ResultSlot>()).released = true;
        }
    }
    let event_loop = crate::EventLoop::builder()
        .with_any_thread(true)
        .build()
        .unwrap();
    let (proxy, _events) = crate::BlitzShellProxy::new(event_loop.create_proxy());
    let shared = Arc::new(Shared::new(proxy));
    let item = Item {
        engine: Arc::downgrade(&shared),
        grant: Arc::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")),
        name: "manifest".into(),
        uri: "fixture:/manifest".into(),
        path: String::new(),
        folder: false,
    };
    let mut slot = ResultSlot {
        stream: std::ptr::null(),
        released: false,
    };
    let callbacks = Completion {
        context: std::ptr::from_mut(&mut slot).cast(),
        complete: Some(complete),
        release: Some(release),
    };
    let mut info = std::mem::MaybeUninit::uninit();
    assert_eq!(
        unsafe { domleaf_storage_item_info(&item, info.as_mut_ptr()) },
        0
    );
    assert_eq!(unsafe { info.assume_init() }.local_path.length, 0);
    let id = item
        .submit_open(&shared, 0, callbacks)
        .unwrap_or_else(|error| panic!("{}", error.message));
    let Some(Work::OpenStorage { grant, mode }) = shared.start_operation(id) else {
        panic!("Missing open operation");
    };
    open(&shared, id, grant, mode);
    drop(item);
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !slot.released && std::time::Instant::now() < limit {
        shared.finish_stream_opens();
        std::thread::yield_now();
    }
    assert!(slot.released && !slot.stream.is_null());
    verify_create_cancellation(&shared);
    drop(shared);
    let mut data = [0; 8];
    let mut count = 0;
    assert_eq!(
        unsafe {
            stream::domleaf_stream_io(slot.stream, 1, data.as_mut_ptr(), data.len(), &mut count)
        },
        0
    );
    unsafe {
        stream::domleaf_stream_release(slot.stream);
    }
    assert_eq!(&data[..count], &include_bytes!("../Cargo.toml")[..8]);
}

#[cfg(all(test, windows))]
fn verify_create_cancellation(shared: &Arc<Shared>) {
    use crate::runtime::operation::{Completion, OperationResult, Work};
    use std::ffi::c_void;
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let path = std::env::temp_dir().join(format!(
        "Domleaf-create-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let item = Item::selected(shared, path.clone(), false)
        .unwrap_or_else(|error| panic!("{}", error.message));
    let mut terminal = [0u32; 4];
    unsafe extern "C" fn complete(context: *mut c_void, _: u64, result: *const OperationResult) {
        unsafe {
            let counts = &mut *context.cast::<[u32; 4]>();
            counts[0] += 1;
            counts[1] = (*result).reason;
            counts[2] = (*result).outcome;
        }
    }
    unsafe extern "C" fn release(context: *mut c_void) {
        unsafe {
            (*context.cast::<[u32; 4]>())[3] += 1;
        }
    }
    let callbacks = Completion {
        context: std::ptr::from_mut(&mut terminal).cast(),
        complete: Some(complete),
        release: Some(release),
    };
    let id = item
        .submit_open(shared, 1, callbacks)
        .unwrap_or_else(|error| panic!("{}", error.message));
    let Some(Work::OpenStorage { grant, mode }) = shared.start_operation(id) else {
        panic!("Missing create");
    };
    open(shared, id, grant, mode);
    let limit = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    shared.cancel_operation(id);
    loop {
        shared.finish_stream_opens();
        if terminal[3] != 0 {
            break;
        }
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    assert_eq!(terminal, [1, 1, 2, 1]);
    loop {
        if std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .is_ok()
        {
            break;
        }
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    terminal.fill(0);
    let pending = item
        .submit_open(shared, 0, callbacks)
        .unwrap_or_else(|error| panic!("{}", error.message));
    let queued = Stream::new(
        std::fs::File::open(&path).unwrap(),
        false,
        Arc::new(path.clone()),
    )
    .unwrap_or_else(|error| panic!("{}", error.message));
    let late = Stream::new(
        std::fs::File::open(&path).unwrap(),
        false,
        Arc::new(path.clone()),
    )
    .unwrap_or_else(|error| panic!("{}", error.message));
    let queued_ref = Arc::downgrade(&queued);
    let late_ref = Arc::downgrade(&late);
    shared.stream_opened(pending, Ok(queued));
    shared.stop();
    shared.cancel_pending();
    assert!(
        queued_ref.upgrade().is_none(),
        "shutdown retained the queued stream"
    );
    shared.stream_opened(pending, Ok(late));
    assert!(
        late_ref.upgrade().is_none(),
        "shutdown retained the late stream"
    );
    assert_eq!(terminal, [1, 3, 2, 1]);
    let limit = Instant::now() + Duration::from_secs(10);
    while std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .is_err()
    {
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    std::fs::remove_file(path).unwrap();
}

pub(crate) fn open(shared: &Arc<Shared>, id: u64, grant: Arc<PathBuf>, mode: u32) {
    let engine = Arc::downgrade(shared);
    let started = std::thread::Builder::new()
        .name("Domleaf file open".into())
        .spawn(move || {
            let Some(shared) = engine.upgrade() else {
                return;
            };
            if !shared.can_deliver(id) {
                return;
            }
            let mut options = std::fs::OpenOptions::new();
            match mode {
                0 => {
                    options.read(true);
                }
                1 => {
                    options.write(true).create_new(true);
                }
                2 => {
                    options.write(true).create(true).truncate(true);
                }
                _ => {
                    options.append(true).create(true);
                }
            }
            let result = options
                .open(&*grant)
                .map_err(stream::io_error)
                .and_then(|file| Stream::new(file, mode != 0, grant));
            shared.stream_opened(id, result);
        });
    if let Err(error) = started {
        shared.finish_error(id, &stream::io_error(error));
    }
}
