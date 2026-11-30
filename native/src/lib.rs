#![allow(non_snake_case, reason = "The cdylib must be named Domleaf.dll.")]

use std::cell::RefCell;
use std::ptr;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::thread::{self, ThreadId};

use blitz_shell::{BlitzShellEvent, BlitzShellProxy, ControlFlow, EventLoop};
use domleaf_core::ModelHost;
#[cfg(windows)]
use winit::platform::windows::EventLoopBuilderExtWindows;

mod app;
mod clipboard;
mod dom;
mod model;
mod ffi;
mod platform;
mod runtime;

pub use ffi::*;
use runtime::{PendingRequests, Request, Shared};

#[cfg(test)]
mod abi_tests;

pub use model::*;
pub use dom::{EngineDocument, EngineEvent, EngineNodes, EnginePoint, EngineRect};

use app::{App, WindowOptions};

pub struct Engine {
    thread: ThreadId,
    shared: Arc<Shared>,
    host: Rc<NativeModelHost>,
    event_loop: RefCell<Option<(EventLoop, Receiver<BlitzShellEvent>)>>,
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
            shared: Arc::new(Shared::new(proxy)),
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
        let id = shared.next_window_id()?;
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
