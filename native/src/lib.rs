#![allow(non_snake_case, reason = "The cdylib must be named Domleaf.dll.")]

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::rc::Rc;
use std::slice::from_raw_parts;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, ThreadId};

use blitz_shell::{BlitzShellEvent, BlitzShellProxy, ControlFlow, EventLoop};
use domleaf_core::ModelHost;
#[cfg(windows)]
use winit::platform::windows::EventLoopBuilderExtWindows;

mod app;
mod clipboard;
mod dom;
mod model;

#[cfg(test)]
mod abi_tests;

pub use model::*;
pub use dom::{EngineDocument, EngineEvent, EngineNodes, EnginePoint, EngineRect};

use app::{App, WindowOptions};

pub const DOMLEAF_ABI_VERSION: u32 = 7;

pub const DOMLEAF_STATUS_OK: u32 = 0;
pub const DOMLEAF_STATUS_INVALID_ARGUMENT: u32 = 1;
pub const DOMLEAF_STATUS_WRONG_THREAD: u32 = 2;
pub const DOMLEAF_STATUS_FAILURE: u32 = 3;
pub const DOMLEAF_STATUS_PANIC: u32 = 4;

pub const DOMLEAF_CHROME_NATIVE: u32 = 0;
pub const DOMLEAF_CHROME_CUSTOM: u32 = 1;

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineBytes {
    pub data: *mut u8,
    pub length: usize,
}

fn owned_bytes(value: String) -> EngineBytes {
    let bytes = value.into_bytes().into_boxed_slice();
    EngineBytes { length: bytes.len(), data: Box::into_raw(bytes).cast() }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineStringView {
    pub data: *const u8,
    pub length: usize,
}

fn string_view(text: &str) -> EngineStringView {
    EngineStringView { data: text.as_ptr(), length: text.len() }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineWindowOptions {
    pub title: EngineStringView,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    pub chrome: u32,
    pub resizable: u8,
    pub maximized: u8,
    pub icon_path: EngineStringView,
}

pub(crate) enum Request {
    Clipboard(clipboard::ClipboardRequest, Option<String>),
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
    proxy: BlitzShellProxy,
    next_window: AtomicU64,
}

impl Shared {
    fn send(&self, request: Request) {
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

pub struct Engine {
    thread: ThreadId,
    shared: Arc<Shared>,
    host: Rc<NativeModelHost>,
    event_loop: RefCell<Option<(EventLoop, Receiver<BlitzShellEvent>)>>,
}

pub(crate) struct CallError {
    status: u32,
    pub(crate) message: String,
}

impl CallError {
    fn invalid(message: &str) -> Self {
        Self {
            status: DOMLEAF_STATUS_INVALID_ARGUMENT,
            message: message.to_owned(),
        }
    }

    fn failure(message: String) -> Self {
        Self {
            status: DOMLEAF_STATUS_FAILURE,
            message,
        }
    }
}

fn call(operation: impl FnOnce() -> Result<(), CallError>) -> u32 {
    let (status, message) = match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(())) => return DOMLEAF_STATUS_OK,
        Ok(Err(error)) => (error.status, error.message),
        Err(payload) => {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| {
                    payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_owned())
                })
                .unwrap_or_else(|| "panic in the engine".to_owned());
            (DOMLEAF_STATUS_PANIC, message)
        }
    };
    LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(message));
    status
}

pub(crate) unsafe fn read_slice<'input>(
    data: *const u8,
    length: usize,
) -> Result<&'input [u8], CallError> {
    if length == 0 {
        return Ok(&[]);
    }
    if data.is_null() {
        return Err(CallError::invalid("a null pointer has a nonzero length"));
    }
    Ok(unsafe { from_raw_parts(data, length) })
}

pub(crate) unsafe fn read_text(view: EngineStringView) -> Result<String, CallError> {
    let bytes = unsafe { read_slice(view.data, view.length) }?;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| CallError::invalid("text is not valid UTF-8"))
}

unsafe fn shared<'engine>(engine: *mut Engine) -> Result<&'engine Shared, CallError> {
    if engine.is_null() {
        return Err(CallError::invalid("engine pointer is null"));
    }
    Ok(unsafe { &*ptr::addr_of!((*engine).shared) })
}

unsafe fn owned<'engine>(engine: *mut Engine) -> Result<&'engine Engine, CallError> {
    if engine.is_null() {
        return Err(CallError::invalid("engine pointer is null"));
    }
    if unsafe { ptr::addr_of!((*engine).thread).read() } != thread::current().id() {
        return Err(CallError {
            status: DOMLEAF_STATUS_WRONG_THREAD,
            message: "the call must come from the thread that created the engine".to_owned(),
        });
    }
    Ok(unsafe { &*engine })
}

#[unsafe(no_mangle)]
pub extern "C" fn domleaf_abi_version() -> u32 {
    DOMLEAF_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn domleaf_last_error_message() -> EngineBytes {
    let message = LAST_ERROR
        .with(|slot| slot.borrow().clone())
        .unwrap_or_default();
    owned_bytes(message)
}

/// # Safety
///
/// `bytes` must be an owned byte buffer returned by this library and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_bytes_free(bytes: EngineBytes) {
    if !bytes.data.is_null() {
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(bytes.data, bytes.length)) });
    }
}

/// # Safety
///
/// `callbacks` must point to a table whose functions stay callable until `domleaf_free`;
/// `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_new(
    callbacks: *const EngineHostCallbacks,
    output: *mut *mut Engine,
) -> u32 {
    call(|| {
        if callbacks.is_null() || output.is_null() {
            return Err(CallError::invalid("callbacks and output must not be null"));
        }
        let mut builder = EventLoop::builder();
        #[cfg(windows)]
        builder.with_any_thread(true);
        let event_loop = builder
            .build()
            .map_err(|error| CallError::failure(format!("the event loop failed: {error}")))?;
        event_loop.set_control_flow(ControlFlow::Wait);
        let (proxy, events) = BlitzShellProxy::new(event_loop.create_proxy());
        let engine = Engine {
            thread: thread::current().id(),
            shared: Arc::new(Shared {
                requests: Mutex::default(),
                proxy,
                next_window: AtomicU64::new(1),
            }),
            host: NativeModelHost::new(unsafe { callbacks.read() }),
            event_loop: RefCell::new(Some((event_loop, events))),
        };
        unsafe { output.write(Box::into_raw(Box::new(engine))) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be null or a pointer from `domleaf_new` that is not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_free(engine: *mut Engine) -> u32 {
    call(|| {
        if engine.is_null() {
            return Ok(());
        }
        unsafe { owned(engine) }?;
        let engine = unsafe { Box::from_raw(engine) };
        drop(PendingRequests::new(engine.shared.take(), &|root| engine.host.release(root)));
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`; the views and `options` must be readable and `output`
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_open(
    engine: *mut Engine,
    html: EngineStringView,
    uri: EngineStringView,
    root: u64,
    options: *const EngineWindowOptions,
    output: *mut u64,
) -> u32 {
    call(|| {
        let shared = unsafe { shared(engine) }?;
        if options.is_null() || output.is_null() {
            return Err(CallError::invalid("options and output must not be null"));
        }
        let options = unsafe { WindowOptions::read(options.read()) }?;
        let html = unsafe { read_text(html) }?;
        let uri = unsafe { read_text(uri) }?;
        let id = shared.next_window.fetch_add(1, Ordering::Relaxed);
        shared.send(Request::Open {
            id,
            html,
            uri,
            root,
            options,
        });
        unsafe { output.write(id) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_close(engine: *mut Engine, window: u64) -> u32 {
    call(|| {
        unsafe { shared(engine) }?.send(Request::Close { id: window });
        Ok(())
    })
}

/// # Safety
/// `engine` must come from `domleaf_new`; the host retains its request callback until completion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_update_dom(engine: *mut Engine, window: u64, request: u64) -> u32 {
    call(|| {
        unsafe { shared(engine) }?.send(Request::UpdateDom { window, request });
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`; `property` must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_model_changed(
    engine: *mut Engine,
    object: u64,
    property: EngineStringView,
) -> u32 {
    call(|| {
        let property = unsafe { read_text(property) }?;
        unsafe { shared(engine) }?.send(Request::Changed {
            object,
            property: (!property.is_empty()).then_some(property),
        });
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_wake(engine: *mut Engine) -> u32 {
    call(|| {
        unsafe { shared(engine) }?.send(Request::Posted);
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_quit(engine: *mut Engine) -> u32 {
    call(|| {
        unsafe { shared(engine) }?.send(Request::Quit);
        Ok(())
    })
}

/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_run(engine: *mut Engine) -> u32 {
    call(|| {
        let engine = unsafe { owned(engine) }?;
        let (event_loop, events) = engine
            .event_loop
            .borrow_mut()
            .take()
            .ok_or_else(|| CallError::failure("the engine has already run".to_owned()))?;
        let app = App::new(
            Rc::clone(&engine.host),
            Arc::clone(&engine.shared),
            engine.shared.proxy.clone(),
            events,
        );
        event_loop
            .run_app(app)
            .map_err(|error| CallError::failure(format!("the event loop failed: {error}")))
    })
}
