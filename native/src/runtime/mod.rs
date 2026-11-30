use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use blitz_shell::BlitzShellProxy;

use crate::app::WindowOptions;
use crate::clipboard::ClipboardRequest;

pub(crate) enum Request {
    Clipboard(ClipboardRequest, Option<String>),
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
    Quit,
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

pub(crate) struct Shared {
    requests: Mutex<Vec<Request>>,
    pub(crate) proxy: BlitzShellProxy,
    next_window: AtomicU64,
}

impl Shared {
    pub(crate) fn new(proxy: BlitzShellProxy) -> Self {
        Self { requests: Mutex::default(), proxy, next_window: AtomicU64::new(1) }
    }

    pub(crate) fn next_window_id(&self) -> Result<u64, crate::CallError> {
        self.next_window
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| crate::CallError::failure("window IDs exhausted".to_owned()))
    }

    pub(crate) fn send(&self, request: Request) {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        self.proxy.wake_up();
    }

    pub(crate) fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *self.requests.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }
}
