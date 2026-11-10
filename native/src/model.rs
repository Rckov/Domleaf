use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use engine_core::{ModelHost, ObjectRef, ResourceLoader, Value};

use crate::document::document;
use crate::{
    Engine, EngineAccess, EngineStringView, NativeCallError, borrow_engine, read_optional_utf8,
    read_sized, run_ffi_call,
};

pub const ENGINE_VALUE_NULL: u32 = 0;
pub const ENGINE_VALUE_BOOL: u32 = 1;
pub const ENGINE_VALUE_INT: u32 = 2;
pub const ENGINE_VALUE_FLOAT: u32 = 3;
pub const ENGINE_VALUE_TEXT: u32 = 4;
pub const ENGINE_VALUE_OBJECT: u32 = 5;

/// A model value crossing the ABI; only the field selected by `kind` is meaningful.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineValue {
    pub kind: u32,
    pub boolean: u8,
    pub integer: i64,
    pub number: f64,
    pub text: EngineStringView,
    pub object: u64,
}

/// A borrowed attribute passed to `create_component`.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineAttribute {
    pub name: EngineStringView,
    pub value: EngineStringView,
}

type UserData = *mut c_void;

/// Functions through which the engine reaches the application.
///
/// Callbacks returning `u8` return 1 on success and 0 on failure; after a failure the engine asks
/// `error_message` for the reason. Text and bytes a callback returns must stay valid until the next
/// callback on the same engine. Callbacks run on the engine thread while the engine is busy, so
/// they may call only `engine_model_changed`, `engine_wake` and `engine_last_error_message`;
/// `dispatch_posted`, `window_closed` and `diagnostics_available` run outside a call and may use
/// the whole ABI.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineHostCallbacks {
    pub size: u32,
    pub user_data: UserData,
    pub get_property:
        Option<unsafe extern "C" fn(UserData, u64, EngineStringView, *mut EngineValue) -> u8>,
    pub set_property:
        Option<unsafe extern "C" fn(UserData, u64, EngineStringView, *const EngineValue) -> u8>,
    pub can_execute: Option<unsafe extern "C" fn(UserData, u64, *const EngineValue, *mut u8) -> u8>,
    pub execute: Option<unsafe extern "C" fn(UserData, u64, *const EngineValue) -> u8>,
    pub convert: Option<
        unsafe extern "C" fn(
            UserData,
            EngineStringView,
            *const EngineValue,
            *mut EngineValue,
        ) -> u8,
    >,
    pub list_length: Option<unsafe extern "C" fn(UserData, u64, *mut i64) -> u8>,
    pub list_item: Option<unsafe extern "C" fn(UserData, u64, u64, *mut EngineValue) -> u8>,
    pub display: Option<unsafe extern "C" fn(UserData, u64, *mut EngineStringView) -> u8>,
    pub equals: Option<unsafe extern "C" fn(UserData, u64, u64, *mut u8) -> u8>,
    pub create_component: Option<
        unsafe extern "C" fn(
            UserData,
            EngineStringView,
            *const EngineAttribute,
            usize,
            *mut EngineValue,
        ) -> u8,
    >,
    pub retain: Option<unsafe extern "C" fn(UserData, u64)>,
    pub release: Option<unsafe extern "C" fn(UserData, u64)>,
    pub error_message: Option<unsafe extern "C" fn(UserData, *mut EngineStringView)>,
    pub load_resource: Option<
        unsafe extern "C" fn(UserData, EngineStringView, *mut EngineStringView, *mut u8) -> u8,
    >,
    pub dispatch_posted: Option<unsafe extern "C" fn(UserData)>,
    pub window_closed: Option<unsafe extern "C" fn(UserData, u64)>,
    pub diagnostics_available: Option<unsafe extern "C" fn(UserData)>,
}

/// Requests other threads leave for the engine thread.
#[derive(Default)]
pub(crate) struct Signals {
    changes: Mutex<Vec<(u64, Option<String>)>>,
    posted: AtomicBool,
    /// The message-only window that wakes the message loop, or 0 before the host creates it.
    pub(crate) wake_window: AtomicIsize,
}

impl Signals {
    fn push(&self, object: u64, property: Option<String>) {
        self.changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((object, property));
        crate::host::wake(self);
    }

    fn post(&self) {
        self.posted.store(true, Ordering::Release);
        crate::host::wake(self);
    }

    pub(crate) fn take_changes(&self) -> Vec<(u64, Option<String>)> {
        std::mem::take(&mut *self.changes.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.posted.load(Ordering::Acquire)
            || !self
                .changes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
    }

    pub(crate) fn take_posted(&self) -> bool {
        self.posted.swap(false, Ordering::AcqRel)
    }
}

/// Applies the model changes reported since the last call.
pub(crate) fn apply_signals(access: &mut EngineAccess<'_>) -> Result<(), NativeCallError> {
    for (object, property) in access.engine().signals.take_changes() {
        access.core.model_changed(object, property.as_deref())?;
    }
    Ok(())
}

/// The application model behind host callbacks.
pub(crate) struct NativeModelHost {
    this: Weak<NativeModelHost>,
    pub(crate) callbacks: EngineHostCallbacks,
}

fn view(text: &str) -> EngineStringView {
    EngineStringView {
        data: text.as_ptr(),
        length: text.len(),
    }
}

/// Copies a view returned by a callback.
fn copy(view: EngineStringView) -> Result<String, String> {
    // SAFETY: the callback contract keeps returned text valid until the next callback.
    unsafe { read_optional_utf8(view) }
        .map(Option::unwrap_or_default)
        .map_err(|error| error.message)
}

impl NativeModelHost {
    fn failure(&self) -> String {
        let mut message = EngineStringView {
            data: ptr::null(),
            length: 0,
        };
        if let Some(error_message) = self.callbacks.error_message {
            // SAFETY: the function pointer and user data come from the application.
            unsafe { error_message(self.callbacks.user_data, &mut message) };
        }
        match copy(message) {
            Ok(text) if !text.is_empty() => text,
            _ => "the application callback failed".to_owned(),
        }
    }

    fn check(&self, status: u8) -> Result<(), String> {
        if status == 1 {
            Ok(())
        } else {
            Err(self.failure())
        }
    }

    fn input(&self, value: &Value) -> EngineValue {
        let mut result = empty_value();
        match value {
            Value::Null => {}
            Value::Bool(value) => {
                result.kind = ENGINE_VALUE_BOOL;
                result.boolean = u8::from(*value);
            }
            Value::Int(value) => {
                result.kind = ENGINE_VALUE_INT;
                result.integer = *value;
            }
            Value::Float(value) => {
                result.kind = ENGINE_VALUE_FLOAT;
                result.number = *value;
            }
            Value::Text(text) => {
                result.kind = ENGINE_VALUE_TEXT;
                result.text = view(text);
            }
            Value::Object(object) => {
                result.kind = ENGINE_VALUE_OBJECT;
                result.object = object.id();
            }
        }
        result
    }

    fn output(&self, value: EngineValue) -> Result<Value, String> {
        Ok(match value.kind {
            ENGINE_VALUE_NULL => Value::Null,
            ENGINE_VALUE_BOOL => Value::Bool(value.boolean != 0),
            ENGINE_VALUE_INT => Value::Int(value.integer),
            ENGINE_VALUE_FLOAT => Value::Float(value.number),
            ENGINE_VALUE_TEXT => Value::Text(copy(value.text)?),
            ENGINE_VALUE_OBJECT if value.object != 0 => {
                let host: Rc<dyn ModelHost> = self
                    .this
                    .upgrade()
                    .ok_or_else(|| "the model host was released".to_owned())?;
                Value::Object(ObjectRef::adopt(value.object, host))
            }
            kind => {
                return Err(format!(
                    "the application returned an unknown value kind {kind}"
                ));
            }
        })
    }
}

fn empty_value() -> EngineValue {
    EngineValue {
        kind: ENGINE_VALUE_NULL,
        boolean: 0,
        integer: 0,
        number: 0.0,
        text: EngineStringView {
            data: ptr::null(),
            length: 0,
        },
        object: 0,
    }
}

/// Calls a required callback; `engine_set_host_callbacks` rejects tables without them.
macro_rules! call {
    ($self:ident, $name:ident ( $($argument:expr),* )) => {{
        let function = $self.callbacks.$name.ok_or_else(|| {
            concat!("the ", stringify!($name), " callback is missing").to_owned()
        })?;
        // SAFETY: the function pointer and user data come from the application, and every
        // pointer argument refers to storage that lives for the call.
        unsafe { function($self.callbacks.user_data, $($argument),*) }
    }};
}

impl ModelHost for NativeModelHost {
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String> {
        let mut result = empty_value();
        let status = call!(self, get_property(object, view(name), &mut result));
        self.check(status)?;
        self.output(result)
    }

    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String> {
        let value = self.input(value);
        let status = call!(self, set_property(object, view(name), &value));
        self.check(status)
    }

    fn can_execute(&self, command: u64, parameter: &Value) -> Result<bool, String> {
        let parameter = self.input(parameter);
        let mut result = 0;
        let status = call!(self, can_execute(command, &parameter, &mut result));
        self.check(status)?;
        Ok(result != 0)
    }

    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String> {
        let parameter = self.input(parameter);
        let status = call!(self, execute(command, &parameter));
        self.check(status)
    }

    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String> {
        let value = self.input(value);
        let mut result = empty_value();
        let status = call!(self, convert(view(converter), &value, &mut result));
        self.check(status)?;
        self.output(result)
    }

    fn list_length(&self, object: u64) -> Result<Option<usize>, String> {
        let mut result = -1;
        let status = call!(self, list_length(object, &mut result));
        self.check(status)?;
        Ok(usize::try_from(result).ok())
    }

    fn list_item(&self, object: u64, index: usize) -> Result<Value, String> {
        let mut result = empty_value();
        let status = call!(self, list_item(object, index as u64, &mut result));
        self.check(status)?;
        self.output(result)
    }

    fn display(&self, object: u64) -> Result<String, String> {
        let mut result = EngineStringView {
            data: ptr::null(),
            length: 0,
        };
        let status = call!(self, display(object, &mut result));
        self.check(status)?;
        copy(result)
    }

    fn equals(&self, left: u64, right: u64) -> Result<bool, String> {
        let mut result = 0;
        let status = call!(self, equals(left, right, &mut result));
        self.check(status)?;
        Ok(result != 0)
    }

    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String> {
        let attributes: Vec<EngineAttribute> = attributes
            .iter()
            .map(|(name, value)| EngineAttribute {
                name: view(name),
                value: view(value),
            })
            .collect();
        let mut result = empty_value();
        let status = call!(
            self,
            create_component(
                view(tag),
                attributes.as_ptr(),
                attributes.len(),
                &mut result
            )
        );
        self.check(status)?;
        match self.output(result)? {
            Value::Null => Ok(None),
            value => Ok(Some(value)),
        }
    }

    fn retain(&self, object: u64) {
        if let Some(retain) = self.callbacks.retain {
            // SAFETY: the function pointer and user data come from the application.
            unsafe { retain(self.callbacks.user_data, object) };
        }
    }

    fn release(&self, object: u64) {
        if let Some(release) = self.callbacks.release {
            // SAFETY: the function pointer and user data come from the application.
            unsafe { release(self.callbacks.user_data, object) };
        }
    }
}

/// Resources supplied by the application.
struct NativeLoader {
    model: Rc<NativeModelHost>,
}

// SAFETY: the core calls the loader only from inside engine calls, which run on the owning
// thread; the `Send + Sync` bounds exist because Blitz demands them of its network provider.
unsafe impl Send for NativeLoader {}
// SAFETY: as above.
unsafe impl Sync for NativeLoader {}

impl ResourceLoader for NativeLoader {
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
        let callbacks = &self.model.callbacks;
        let Some(load_resource) = callbacks.load_resource else {
            return Ok(None);
        };
        let mut bytes = EngineStringView {
            data: ptr::null(),
            length: 0,
        };
        let mut found = 0;
        // SAFETY: the function pointer and user data come from the application.
        let status =
            unsafe { load_resource(callbacks.user_data, view(uri), &mut bytes, &mut found) };
        self.model.check(status)?;
        if found == 0 {
            return Ok(None);
        }
        // SAFETY: returned bytes stay valid until the next callback.
        let data = unsafe { crate::read_slice(bytes.data, bytes.length, "resource bytes") }
            .map_err(|error| error.message)?;
        Ok(Some(data.to_vec()))
    }
}

/// # Safety
///
/// `callbacks` must point to an `EngineHostCallbacks` of at least `callbacks->size` bytes whose
/// functions stay callable, with that user data, until the engine is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_set_host_callbacks(
    engine: *mut Engine,
    callbacks: *const EngineHostCallbacks,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        let defaults = EngineHostCallbacks {
            size: size_of::<EngineHostCallbacks>() as u32,
            user_data: ptr::null_mut(),
            get_property: None,
            set_property: None,
            can_execute: None,
            execute: None,
            convert: None,
            list_length: None,
            list_item: None,
            display: None,
            equals: None,
            create_component: None,
            retain: None,
            release: None,
            error_message: None,
            load_resource: None,
            dispatch_posted: None,
            window_closed: None,
            diagnostics_available: None,
        };
        // SAFETY: required by the function contract.
        let callbacks = unsafe { read_sized(callbacks, defaults, "host callbacks")? };
        let required = [
            callbacks.get_property.is_some(),
            callbacks.set_property.is_some(),
            callbacks.can_execute.is_some(),
            callbacks.execute.is_some(),
            callbacks.convert.is_some(),
            callbacks.list_length.is_some(),
            callbacks.list_item.is_some(),
            callbacks.display.is_some(),
            callbacks.equals.is_some(),
            callbacks.create_component.is_some(),
            callbacks.retain.is_some(),
            callbacks.release.is_some(),
            callbacks.error_message.is_some(),
        ];
        if required.contains(&false) {
            return Err(NativeCallError::invalid(
                "every model callback except load_resource, dispatch_posted, window_closed and diagnostics_available is required",
            ));
        }
        let model = Rc::new_cyclic(|this| NativeModelHost {
            this: this.clone(),
            callbacks,
        });
        engine.core.set_model_host(model.clone())?;
        engine.core.set_resource_loader(Arc::new(NativeLoader {
            model: Rc::clone(&model),
        }))?;
        engine.model = Some(model);
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`. The call takes over one reference
/// to `root`, also on failure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_bind(
    engine: *mut Engine,
    document_handle: u64,
    root: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        let model = engine
            .model
            .clone()
            .ok_or_else(|| NativeCallError::invalid("host callbacks are not set"))?;
        if root == 0 {
            return Err(NativeCallError::invalid("root model is zero"));
        }
        let root = Value::Object(ObjectRef::adopt(root, model));
        engine
            .core
            .bind_document(document(document_handle)?, root)?;
        Ok(())
    })
}

/// Reports that a model property changed; a null property means any property or the items of
/// a collection. Callable from any thread while the engine is alive.
///
/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`; `property` must be valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_model_changed(
    engine: *mut Engine,
    object: u64,
    property: EngineStringView,
) -> u32 {
    run_ffi_call(ptr::null_mut(), || {
        if engine.is_null() {
            return Err(NativeCallError::invalid("engine pointer is null"));
        }
        // SAFETY: required by the function contract.
        let property = unsafe { read_optional_utf8(property)? };
        // SAFETY: `signals` is shared and thread-safe; no reference to the rest of the engine is
        // created.
        unsafe { &*ptr::addr_of!((*engine).signals) }.push(object, property);
        Ok(())
    })
}

/// Asks the engine thread to call `dispatch_posted`. Callable from any thread while the engine
/// is alive.
///
/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_wake(engine: *mut Engine) -> u32 {
    run_ffi_call(ptr::null_mut(), || {
        if engine.is_null() {
            return Err(NativeCallError::invalid("engine pointer is null"));
        }
        // SAFETY: as in `engine_model_changed`.
        unsafe { &*ptr::addr_of!((*engine).signals) }.post();
        Ok(())
    })
}

/// Returns the application functions, so they can be called after the engine call ends.
pub(crate) fn callbacks(access: &EngineAccess<'_>) -> Option<EngineHostCallbacks> {
    access.model.as_ref().map(|model| model.callbacks)
}
