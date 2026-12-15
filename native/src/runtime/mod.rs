use std::sync::{Mutex, PoisonError};

use blitz_shell::BlitzShellProxy;

use crate::app::WindowOptions;
use crate::{CallError, DOMLEAF_STATUS_INVALID_STATE};
pub(crate) mod operation;
use operation::{CancellationReason, Completion, Operations, Work};

pub(crate) enum Request {
    Operation(u64),
    Answer(u64, u32),
    CancelOperation(u64),
    Open {
        id: u64,
        uri: String,
        root: u64,
    },
    Configure(u64, crate::app::WindowChange),
    Vote {
        window: u64,
        ticket: u64,
        allow: bool,
    },
    Changed {
        object: u64,
        property: Option<String>,
    },
    Posted,
}

pub(crate) struct PendingRequests<'host> {
    requests: std::vec::IntoIter<Request>,
    release: &'host dyn Fn(u64),
}

impl<'host> PendingRequests<'host> {
    pub(crate) fn new(requests: Vec<Request>, release: &'host dyn Fn(u64)) -> Self {
        Self {
            requests: requests.into_iter(),
            release,
        }
    }
}

impl Iterator for PendingRequests<'_> {
    type Item = Request;

    fn next(&mut self) -> Option<Request> {
        self.requests.next()
    }
}

impl Drop for PendingRequests<'_> {
    fn drop(&mut self) {
        for request in self.requests.by_ref() {
            if let Request::Open { root, .. } = request
                && root != 0
            {
                (self.release)(root);
            }
        }
    }
}

#[derive(Default)]
struct RequestQueue {
    opening_results: std::collections::HashMap<u64, OpeningResult>,
    opening_waiters: std::collections::HashMap<u64, Vec<u64>>,
    requested_before_open: std::collections::HashSet<u64>,
    operations: Operations,
    opened_streams: Vec<(
        u64,
        Result<std::sync::Arc<crate::storage::Stream>, CallError>,
    )>,
    picker_results: Vec<(u64, Result<Vec<std::path::PathBuf>, CallError>)>,
    #[cfg(windows)]
    desktop_results: Vec<(u64, Result<u32, CallError>)>,
    close_pending: std::collections::HashSet<u64>,
    deferred_open: Vec<Request>,
    notified_openings: std::collections::HashSet<u64>,
    exiting: bool,
    open_windows: std::collections::HashSet<u64>,
    opening_windows: std::collections::HashMap<u64, WindowOptions>,
    pending: Vec<Request>,
    last_window: u64,
    stopping: bool,
}

#[derive(Clone)]
pub(crate) enum OpeningResult {
    Open,
    Canceled(CancellationReason),
    Failed(String),
}

impl RequestQueue {
    fn stop(
        &mut self,
    ) -> Vec<(
        u64,
        Result<std::sync::Arc<crate::storage::Stream>, CallError>,
    )> {
        self.stopping = true;
        self.operations.stop();
        std::mem::take(&mut self.opened_streams)
    }

    fn ensure_active(&self) -> Result<(), CallError> {
        if self.stopping {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The application is stopping.".to_owned(),
            });
        }
        Ok(())
    }
}

pub(crate) struct Shared {
    queue: Mutex<RequestQueue>,
    pub(crate) proxy: BlitzShellProxy,
}

impl Shared {
    pub(crate) fn wait_open(&self, owner: u64, id: u64) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(result) = queue.opening_results.get(&owner).cloned() {
            drop(queue);
            self.finish_open_wait(id, &result);
        } else {
            queue.opening_waiters.entry(owner).or_default().push(id);
        }
    }
    pub(crate) fn opening_result(&self, owner: u64, mut result: OpeningResult) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.opening_results.contains_key(&owner) {
            return;
        }
        if queue.requested_before_open.remove(&owner)
            && matches!(result, OpeningResult::Canceled(_))
        {
            result = OpeningResult::Canceled(CancellationReason::Requested);
        }
        queue.opening_results.insert(owner, result.clone());
        let waiters = queue.opening_waiters.remove(&owner).unwrap_or_default();
        drop(queue);
        for id in waiters {
            self.finish_open_wait(id, &result);
        }
    }
    fn finish_open_wait(&self, id: u64, result: &OpeningResult) {
        match result {
            OpeningResult::Open => self.finish_operation(id, Ok(std::ptr::null())),
            OpeningResult::Failed(message) => self.finish_operation(id, Err(message)),
            OpeningResult::Canceled(reason) => {
                self.queue
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .operations
                    .cancel_with(id, *reason);
                self.finish_operation(id, Ok(std::ptr::null()));
            }
        }
    }
    #[cfg(windows)]
    pub(crate) fn start_desktop(self: &std::sync::Arc<Self>, id: u64, kind: u32, target: String) {
        let shared = self.clone();
        let worker = std::thread::Builder::new()
            .name("Domleaf Windows Shell".into())
            .spawn(move || {
                if !shared.can_deliver(id) {
                    return;
                }
                let result = crate::platform::windows::desktop(kind, &target);
                let mut queue = shared.queue.lock().unwrap_or_else(PoisonError::into_inner);
                if queue.stopping {
                    return;
                }
                queue.desktop_results.push((id, result));
                drop(queue);
                shared.proxy.wake_up();
            });
        if let Err(error) = worker {
            self.finish_error(id, &CallError::failure(error.to_string()));
        }
    }
    #[cfg(windows)]
    pub(crate) fn finish_desktop(&self) {
        let results = std::mem::take(
            &mut self
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .desktop_results,
        );
        for (id, result) in results {
            match result {
                Ok(value) => self.finish_operation(id, Ok(std::ptr::from_ref(&value).cast())),
                Err(error) => self.finish_error(id, &error),
            }
        }
    }
    pub(crate) fn submit_operation(
        &self,
        callbacks: Completion,
        work: Work,
    ) -> Result<u64, CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        let dialog_owner = match &work {
            #[cfg(windows)]
            Work::Pick { owner, .. } => Some(owner),
            Work::Clipboard { owner, .. } | Work::Message { owner, .. } => Some(owner),
            _ => None,
        };
        if dialog_owner.is_some_and(|owner| !queue.open_windows.contains(owner)) {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The service needs an open window.".into(),
            });
        }
        if let Work::Dom { owner } = &work
            && !queue.open_windows.contains(owner)
            && !queue.opening_windows.contains_key(owner)
        {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The DOM owner is closed.".into(),
            });
        }
        let close = if let Work::Close(id) = work {
            if id == 0 || id > queue.last_window {
                return Err(CallError::invalid("Unknown window."));
            }
            Some(id)
        } else {
            None
        };
        if let Work::WaitOpen(owner) = work
            && (owner == 0 || owner > queue.last_window)
        {
            return Err(CallError::invalid("Unknown window."));
        }
        let exit = matches!(work, Work::Exit);
        let id = queue.operations.accept(callbacks, work)?;
        if let Some(owner) = close
            && queue.opening_windows.remove(&owner).is_some()
        {
            queue.requested_before_open.insert(owner);
            // The owner's vote may itself be waiting for this child to close.
            if let Some(index) = queue
                .deferred_open
                .iter()
                .position(|request| matches!(request, Request::Open { id, .. } if *id == owner))
            {
                let canceled = queue.deferred_open.remove(index);
                queue.pending.push(canceled);
            }
        }
        if exit {
            queue.exiting = true;
        }
        queue.pending.push(Request::Operation(id));
        drop(queue);
        self.proxy.wake_up();
        Ok(id)
    }

    pub(crate) fn cancel_operation(&self, id: u64) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if !queue.stopping && queue.operations.cancel(id) {
            queue.pending.push(Request::CancelOperation(id));
            drop(queue);
            self.proxy.wake_up();
        }
    }

    pub(crate) fn can_deliver(&self, id: u64) -> bool {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .operations
            .can_deliver(id)
    }

    pub(crate) fn start_operation(&self, id: u64) -> Option<Work> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let RequestQueue {
            operations,
            opening_windows,
            ..
        } = &mut *queue;
        operations.start_unless_opening(id, |owner| opening_windows.contains_key(&owner))
    }

    pub(crate) fn finish_operation(&self, id: u64, value: Result<*const std::ffi::c_void, &str>) {
        let entry = self
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .operations
            .take(id);
        if let Some(entry) = entry {
            entry.finish(id, value);
        }
    }

    pub(crate) fn finish_error(&self, id: u64, error: &CallError) {
        let entry = self
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .operations
            .take(id);
        if let Some(entry) = entry {
            entry.finish_result(id, Err((error.status, &error.message, error.native_code)));
        }
    }

    pub(crate) fn stream_opened(
        &self,
        id: u64,
        stream: Result<std::sync::Arc<crate::storage::Stream>, CallError>,
    ) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.stopping {
            return;
        }
        queue.opened_streams.push((id, stream));
        drop(queue);
        self.proxy.wake_up();
    }

    pub(crate) fn finish_stream_opens(&self) {
        let streams = std::mem::take(
            &mut self
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .opened_streams,
        );
        for (id, stream) in streams {
            match stream {
                Ok(stream) => self.finish_operation(id, Ok(std::sync::Arc::as_ptr(&stream).cast())),
                Err(error) => self.finish_error(id, &error),
            }
        }
    }

    pub(crate) fn picker_done(&self, id: u64, result: Result<Vec<std::path::PathBuf>, CallError>) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .picker_results
            .push((id, result));
        self.proxy.wake_up();
    }

    pub(crate) fn picker_results(&self) -> Vec<(u64, Result<Vec<std::path::PathBuf>, CallError>)> {
        std::mem::take(
            &mut self
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .picker_results,
        )
    }

    pub(crate) fn cancel_pending(&self) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let streams = queue.stop();
        let entries = queue.operations.take_all();
        drop(queue);
        drop(streams);
        for (id, entry) in entries {
            entry.finish(id, Ok(std::ptr::null()));
        }
    }

    pub(crate) fn opened(&self, owner: u64) -> Option<(WindowOptions, Vec<u64>)> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let options = queue.opening_windows.remove(&owner)?;
        queue.open_windows.insert(owner);
        Some((options, queue.operations.waiting_for_document(owner)))
    }

    pub(crate) fn close_owner(&self, owner: u64) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.open_windows.remove(&owner);
        queue.opening_windows.remove(&owner);
        let entries = queue.operations.close_owner(owner);
        drop(queue);
        for (id, entry) in entries {
            entry.finish(id, Ok(std::ptr::null()));
        }
    }

    pub(crate) fn new(proxy: BlitzShellProxy) -> Self {
        Self {
            queue: Mutex::default(),
            proxy,
        }
    }

    pub(crate) fn open(
        &self,
        uri: String,
        root: u64,
        options: WindowOptions,
    ) -> Result<u64, CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        let id = queue
            .last_window
            .checked_add(1)
            .ok_or_else(|| CallError::failure("Window IDs exhausted.".to_owned()))?;
        if queue.exiting || queue.close_pending.contains(&options.owner) {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "A close decision is pending.".into(),
            });
        }
        if options.owner != 0 && !queue.open_windows.contains(&options.owner) {
            return Err(CallError::invalid(
                "An owner must be an open window in this engine.",
            ));
        }
        queue.pending.push(Request::Open { id, uri, root });
        queue.opening_windows.insert(id, options);
        queue.last_window = id;
        drop(queue);
        self.proxy.wake_up();
        Ok(id)
    }

    pub(crate) fn defer_open(&self, id: u64, uri: &str, root: u64) -> bool {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if !queue
            .opening_windows
            .get(&id)
            .is_some_and(|options| queue.close_pending.contains(&options.owner))
        {
            return false;
        }
        queue.deferred_open.push(Request::Open {
            id,
            uri: uri.to_owned(),
            root,
        });
        true
    }

    pub(crate) fn opening_was_notified(&self, id: u64) -> bool {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .notified_openings
            .remove(&id)
    }

    pub(crate) fn resolve_openings(&self, members: &[u64], commit: bool) -> Vec<u64> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let mut canceled = Vec::new();
        if commit {
            canceled.extend(
                queue
                    .opening_windows
                    .extract_if(|_, options| members.contains(&options.owner))
                    .map(|(id, _)| id),
            );
            queue.notified_openings.extend(canceled.iter().copied());
        }
        let deferred = std::mem::take(&mut queue.deferred_open);
        queue.pending.extend(deferred);
        drop(queue);
        self.proxy.wake_up();
        canceled
    }

    pub(crate) fn is_opening(&self, id: u64) -> bool {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .opening_windows
            .contains_key(&id)
    }

    pub(crate) fn opening_options(&self, id: u64) -> Option<WindowOptions> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .opening_windows
            .get(&id)
            .cloned()
    }

    pub(crate) fn configure(
        &self,
        id: u64,
        change: crate::app::WindowChange,
    ) -> Result<(), CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        if let Some(options) = queue.opening_windows.get_mut(&id) {
            options.update(change);
        } else if queue.open_windows.contains(&id) {
            queue.pending.push(Request::Configure(id, change));
        } else {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The window is closed.".into(),
            });
        }
        drop(queue);
        self.proxy.wake_up();
        Ok(())
    }

    pub(crate) fn begin_close(&self, members: &[u64]) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.close_pending.extend(members);
    }

    pub(crate) fn end_close(&self, veto_exit: bool) -> Vec<u64> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if veto_exit {
            queue.exiting = false;
        }
        let RequestQueue {
            operations,
            close_pending,
            ..
        } = &mut *queue;
        let waiters = operations.join_close(close_pending, veto_exit);
        close_pending.clear();
        waiters
    }

    pub(crate) fn send(&self, request: Request) -> Result<(), CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        queue.pending.push(request);
        drop(queue);
        self.proxy.wake_up();
        Ok(())
    }

    pub(crate) fn take(&self) -> Vec<Request> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let mut requests = std::mem::take(&mut queue.pending);
        if queue.stopping {
            requests.append(&mut queue.deferred_open);
        }
        requests
    }

    pub(crate) fn stop_if_idle(&self) -> bool {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if !queue.pending.is_empty() {
            return queue.stopping;
        }
        let streams = queue.stop();
        drop(queue);
        drop(streams);
        true
    }

    pub(crate) fn stop(&self) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let streams = queue.stop();
        drop(queue);
        drop(streams);
        self.proxy.wake_up();
    }

    pub(crate) fn ensure_active(&self) -> Result<(), CallError> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ensure_active()
    }

    pub(crate) fn stopping(&self) -> bool {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .stopping
    }
}
