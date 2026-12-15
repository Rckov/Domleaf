//! Native ABI for the Domleaf window loop, host callbacks and desktop services.
#![allow(non_snake_case, reason = "The cdylib must be named Domleaf.dll.")]

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::{self, ThreadId};

use blitz_shell::{BlitzShellEvent, BlitzShellProxy, ControlFlow, EventLoop};
use domleaf_core::ModelHost;
#[cfg(windows)]
use winit::platform::windows::EventLoopBuilderExtWindows;

mod app;
mod clipboard;
#[cfg(windows)]
mod desktop;
mod dom;
mod ffi;
mod model;
mod picker;
mod platform;
#[cfg(windows)]
mod preferences;
mod runtime;
mod storage;

pub use ffi::*;
use runtime::{PendingRequests, Request, Shared};

#[cfg(test)]
mod abi_tests;

pub use dom::{EngineDocument, EngineEvent, EngineNodes, EnginePoint, EngineRect};
pub use model::*;

use app::{App, WindowOptions};

/// An application engine owned by its creating thread.
pub struct Engine {
    #[cfg(windows)]
    preferences: Rc<preferences::Preferences>,
    busy: Cell<bool>,
    thread: ThreadId,
    shared: Arc<Shared>,
    host: Rc<NativeModelHost>,
    event_loop: RefCell<Option<(EventLoop, Receiver<BlitzShellEvent>)>>,
}

impl Engine {
    fn finish(&self) {
        #[cfg(windows)]
        self.preferences.stop();
        self.shared.stop();
        self.shared.cancel_pending();
        drop(PendingRequests::new(self.shared.take(), &|root| {
            self.host.release(root)
        }));
    }
}

struct RunCleanup<'a>(&'a Engine);

/// Waits for native window creation. Canceling this wait leaves creation pending.
///
/// # Safety
/// The engine lives throughout this any-thread submission. Cancellation stops only the caller's wait.
/// `output` must be writable. On acceptance, keep the callbacks and their context valid
/// through the release callback. Callbacks must not unwind across the ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_wait_open(
    engine: *mut Engine,
    window: u64,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe {
            output.write(0);
        }
        let id = unsafe { shared(engine) }?
            .submit_operation(callbacks, runtime::operation::Work::WaitOpen(window))?;
        unsafe {
            output.write(id);
        }
        Ok(())
    })
}

impl Drop for RunCleanup<'_> {
    fn drop(&mut self) {
        self.0.finish();
        self.0.busy.set(false);
    }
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
            native_code: None,
            status: DOMLEAF_STATUS_WRONG_THREAD,
            message: "the call must come from the thread that created the engine".to_owned(),
        });
    }
    Ok(unsafe { &*engine })
}

/// Creates the engine on the calling UI thread.
///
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
            #[cfg(windows)]
            preferences: Rc::default(),
            busy: Cell::new(false),
            thread: thread::current().id(),
            shared: Arc::new(Shared::new(proxy)),
            host: NativeModelHost::new(unsafe { callbacks.read() }),
            event_loop: RefCell::new(Some((event_loop, events))),
        };
        unsafe { output.write(Box::into_raw(Box::new(engine))) };
        Ok(())
    })
}

/// Releases the engine and outstanding host references.
///
/// # Safety
///
/// `engine` must be null or a pointer from `domleaf_new` that is not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_free(engine: *mut Engine) -> u32 {
    call(|| {
        if engine.is_null() {
            return Ok(());
        }
        if unsafe { owned(engine) }?.busy.replace(true) {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The engine is running or releasing callbacks.".into(),
            });
        }
        let engine = unsafe { Box::from_raw(engine) };
        engine.finish();
        Ok(())
    })
}

/// Queues creation of a window displaying the requested resource.
///
/// # Safety
///
/// `engine` must come from `domleaf_new`; the views and `options` must be readable and `output`
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_open(
    engine: *mut Engine,
    uri: EngineStringView,
    root: u64,
    options: *const EngineWindowOptions,
    output: *mut u64,
) -> u32 {
    call(|| {
        let shared = &unsafe { owned(engine) }?.shared;
        if options.is_null() || output.is_null() {
            return Err(CallError::invalid("options and output must not be null"));
        }
        unsafe { output.write(0) };
        shared.ensure_active()?;
        let options = unsafe { WindowOptions::read(options.read()) }?;
        let uri = unsafe { read_text(uri) }?;
        if uri.trim().is_empty() {
            return Err(CallError::invalid("A window needs a resource URI."));
        }
        let id = shared.open(uri, root, options)?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Requests a close decision for a window and its descendants.
///
/// # Safety
///
/// `engine` must come from `domleaf_new`.
/// `output` must be writable. On acceptance, keep the callbacks and their context valid
/// through the release callback. Callbacks must not unwind across the ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_request_close(
    engine: *mut Engine,
    window: u64,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    unsafe {
        submit_close(
            engine,
            runtime::operation::Work::Close(window),
            callbacks,
            output,
        )
    }
}

/// Requests an orderly application exit. A window can veto the attempt.
///
/// # Safety
/// Submit on the UI thread. The exit completion borrows a boolean byte on success.
/// `output` must be writable. On acceptance, keep the callbacks and their context valid
/// through the release callback. Callbacks must not unwind across the ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_request_exit(
    engine: *mut Engine,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    unsafe { submit_close(engine, runtime::operation::Work::Exit, callbacks, output) }
}

unsafe fn submit_close(
    engine: *mut Engine,
    work: runtime::operation::Work,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let id = unsafe { owned(engine) }?
            .shared
            .submit_operation(callbacks, work)?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Submits the host's decision for a pending close ticket.
///
/// # Safety
/// Submit the decision ticket on its engine thread. Stale votes never affect later decisions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_vote(
    engine: *mut Engine,
    window: u64,
    ticket: u64,
    allow: u8,
) -> u32 {
    call(|| {
        unsafe { owned(engine) }?.shared.send(Request::Vote {
            window,
            ticket,
            allow: allow != 0,
        })
    })
}

/// Changes the window caption.
///
/// # Safety
/// The engine belongs to the calling UI thread. The title is copied before return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_set_title(
    engine: *mut Engine,
    id: u64,
    title: EngineStringView,
) -> u32 {
    call(|| {
        unsafe { owned(engine) }?
            .shared
            .configure(id, app::WindowChange::Title(unsafe { read_text(title) }?))
    })
}

/// Requests a new client size in CSS pixels.
///
/// # Safety
/// Use the owning engine on the UI thread. Dimensions are logical CSS pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_resize(
    engine: *mut Engine,
    id: u64,
    width: f64,
    height: f64,
) -> u32 {
    call(|| {
        let shared = &unsafe { owned(engine) }?.shared;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(CallError::invalid("Invalid window size."));
        }
        shared.configure(
            id,
            app::WindowChange::Size(winit::dpi::LogicalSize::new(width, height)),
        )
    })
}

/// Requests a restored, minimized or maximized window.
///
/// # Safety
/// Use the owning engine on the UI thread. State changes are confirmed by a later snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_set_state(engine: *mut Engine, id: u64, state: u32) -> u32 {
    call(|| {
        let shared = &unsafe { owned(engine) }?.shared;
        if state > 2 {
            return Err(CallError::invalid("Unknown window state."));
        }
        shared.configure(id, app::WindowChange::State(state as u8))
    })
}

/// Message text and button choices borrowed on submission.
#[repr(C)]
pub struct EngineMessageOptions {
    /// Window or dialog caption in UTF-8.
    pub title: EngineStringView,

    /// Message shown to the user.
    pub text: EngineStringView,

    /// Button combination offered by the dialog.
    pub buttons: u32,

    /// Initially selected message button, or zero for the default.
    pub default_button: u32,
}

/// Queues a message on the owner's modal dialog queue.
///
/// # Safety
/// Provide readable options and an owned UI-thread engine. The engine copies UTF-8 before accepting.
/// A successful result borrows a u32 message choice for the duration of completion.
/// `output` must be writable. On acceptance, keep the callbacks and their context valid
/// through the release callback. Callbacks must not unwind across the ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_show_message(
    engine: *mut Engine,
    owner: u64,
    options: *const EngineMessageOptions,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let shared = &unsafe { owned(engine) }?.shared;
        shared.ensure_active()?;
        let input = unsafe { options.as_ref() }
            .ok_or_else(|| CallError::invalid("Missing message options."))?;
        let options = app::message::MessageOptions {
            title: unsafe { read_text(input.title) }?,
            text: unsafe { read_text(input.text) }?,
            buttons: input.buttons,
            default: match input.default_button {
                0 if input.buttons <= 2 => 1,
                0 => 4,
                other => other,
            },
        };
        if !options.choices().contains(&options.default) {
            return Err(CallError::invalid(
                "Invalid message buttons or default selection.",
            ));
        }
        let id = shared.submit_operation(
            callbacks,
            runtime::operation::Work::Message { owner, options },
        )?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Queues access to the window document on its UI thread.
///
/// # Safety
/// Submit from the engine thread for a live or opening owner. On acceptance, the
/// completion owns its context. The document is borrowed only during successful completion.
/// `output` must be writable. On acceptance, keep the callbacks and their context valid
/// through the release callback. Callbacks must not unwind across the ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_window_update_dom(
    engine: *mut Engine,
    window: u64,
    callbacks: runtime::operation::Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let engine = unsafe { owned(engine) }?;
        let id = engine
            .shared
            .submit_operation(callbacks, runtime::operation::Work::Dom { owner: window })?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Schedules a binding refresh for the named property or collection.
///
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
        })?;
        Ok(())
    })
}

/// Requests a call to the host's dispatch callback on the engine thread.
///
/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_wake(engine: *mut Engine) -> u32 {
    call(|| {
        unsafe { shared(engine) }?.send(Request::Posted)?;
        Ok(())
    })
}

/// Requests forced shutdown on the engine thread.
///
/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_quit(engine: *mut Engine) -> u32 {
    call(|| {
        let engine = unsafe { owned(engine) }?;
        engine.shared.ensure_active()?;
        if engine.busy.replace(true) {
            engine.shared.stop();
        } else {
            drop(RunCleanup(engine));
        }
        Ok(())
    })
}

/// Processes windows and callbacks on the engine thread until the event loop ends.
///
/// # Safety
///
/// `engine` must come from `domleaf_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_run(engine: *mut Engine) -> u32 {
    call(|| {
        let engine = unsafe { owned(engine) }?;
        if engine.busy.get() {
            return Err(CallError {
                native_code: None,
                status: DOMLEAF_STATUS_INVALID_STATE,
                message: "The engine is running or releasing callbacks.".into(),
            });
        }
        let (event_loop, events) =
            engine
                .event_loop
                .borrow_mut()
                .take()
                .ok_or_else(|| CallError {
                    native_code: None,
                    status: DOMLEAF_STATUS_INVALID_STATE,
                    message: "The engine has already run.".into(),
                })?;
        engine.busy.set(true);
        let _cleanup = RunCleanup(engine);
        if engine.shared.stopping() {
            return Ok(());
        }
        let app = App::new(
            #[cfg(windows)]
            engine.preferences.clone(),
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
