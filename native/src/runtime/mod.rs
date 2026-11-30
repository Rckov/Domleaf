use std::sync::{Mutex, PoisonError};

use blitz_shell::BlitzShellProxy;

use crate::{CallError, DOMLEAF_STATUS_INVALID_STATE};
use crate::app::WindowOptions;
pub(crate) mod operation;
use operation::{Completion, Operations, Work};

pub(crate) enum Request {
    Operation(u64),
    CancelOperation(u64),
    Open {
        id: u64,
        html: String,
        uri: String,
        root: u64,
        options: WindowOptions,
    },
    Close {
        id: u64,
    },
    Changed {
        object: u64,
        property: Option<String>,
    },
    Posted,
    UpdateDom { window: u64, request: u64 },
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
    operations: Operations,
    open_windows: std::collections::HashSet<u64>,
    pending: Vec<Request>,
    last_window: u64,
    stopping: bool,
}

impl RequestQueue {
    fn ensure_active(&self) -> Result<(), CallError> {
        if self.stopping {
            return Err(CallError {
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
    pub(crate) fn submit_operation(&self, callbacks: Completion, work: Work) -> Result<u64, CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        if let Work::Clipboard { owner, .. } = &work && !queue.open_windows.contains(owner) {
            return Err(CallError { status: DOMLEAF_STATUS_INVALID_STATE, message: "The clipboard needs an open window.".into() });
        }
        let id = queue.operations.accept(callbacks, work)?;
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

    pub(crate) fn start_operation(&self, id: u64) -> Option<Work> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).operations.start(id)
    }

    pub(crate) fn finish_operation(&self, id: u64, value: Result<*const std::ffi::c_void, &str>) {
        let entry = self.queue.lock().unwrap_or_else(PoisonError::into_inner).operations.take(id);
        if let Some(entry) = entry { entry.finish(id, value); }
    }

    pub(crate) fn cancel_pending(&self) {
        let entries = self.queue.lock().unwrap_or_else(PoisonError::into_inner).operations.shutdown();
        for (id, entry) in entries { entry.finish(id, Ok(std::ptr::null())); }
    }

    pub(crate) fn opened(&self, owner: u64) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).open_windows.insert(owner);
    }

    pub(crate) fn close_owner(&self, owner: u64) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.open_windows.remove(&owner);
        let entries = queue.operations.close_owner(owner);
        drop(queue);
        for (id, entry) in entries { entry.finish(id, Ok(std::ptr::null())); }
    }

    pub(crate) fn new(proxy: BlitzShellProxy) -> Self {
        Self { queue: Mutex::default(), proxy }
    }

    pub(crate) fn open(&self, html: String, uri: String, root: u64, options: WindowOptions) -> Result<u64, CallError> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.ensure_active()?;
        let id = queue.last_window.checked_add(1)
            .ok_or_else(|| CallError::failure("Window IDs exhausted.".to_owned()))?;
        queue.pending.push(Request::Open { id, html, uri, root, options });
        queue.last_window = id;
        drop(queue);
        self.proxy.wake_up();
        Ok(id)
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
        std::mem::take(&mut self.queue.lock().unwrap_or_else(PoisonError::into_inner).pending)
    }

    pub(crate) fn stop_if_idle(&self) -> bool {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.pending.is_empty() {
            queue.stopping = true;
            queue.operations.stop();
        }
        queue.stopping
    }

    pub(crate) fn stop(&self) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.stopping = true;
        queue.operations.stop();
        drop(queue);
        self.proxy.wake_up();
    }

    pub(crate) fn ensure_active(&self) -> Result<(), CallError> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).ensure_active()
    }

    pub(crate) fn stopping(&self) -> bool {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).stopping
    }
}
