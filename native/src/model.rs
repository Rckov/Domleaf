use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Weak as SyncWeak};
use std::thread::{self, ThreadId};

use domleaf_core::{DomAccess, Event, ModelHost, ObjectRef, ResourceLoader, Value};

use crate::{EngineDocument, EngineEvent, EngineStringView, read_slice, read_text, string_view};

/// The binding value is null.
pub const DOMLEAF_VALUE_NULL: u32 = 0;

/// The boolean field contains the value.
pub const DOMLEAF_VALUE_BOOL: u32 = 1;

/// The signed integer field contains the value.
pub const DOMLEAF_VALUE_INT: u32 = 2;

/// The floating-point field contains the value.
pub const DOMLEAF_VALUE_FLOAT: u32 = 3;

/// The text field contains borrowed UTF-8.
pub const DOMLEAF_VALUE_TEXT: u32 = 4;

/// The object field identifies a host model.
pub const DOMLEAF_VALUE_OBJECT: u32 = 5;

/// Tagged binding value. Only the field selected by the tag contains a payload.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineValue {
    /// Tag identifying the active value field.
    pub kind: u32,

    /// Boolean payload. Zero means false.
    pub boolean: u8,

    /// Signed integer payload.
    pub integer: i64,

    /// Floating-point payload.
    pub number: f64,

    /// Borrowed UTF-8 text payload.
    pub text: EngineStringView,

    /// Nonzero host model identifier.
    pub object: u64,
}

/// An attribute name and its value, borrowed for the component factory call.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineAttribute {
    /// Attribute name in UTF-8.
    pub name: EngineStringView,

    /// Attribute value in UTF-8.
    pub value: EngineStringView,
}

type UserData = *mut c_void;
type ErrorMessage = unsafe extern "C" fn(UserData, *mut EngineStringView);
type LoadResource =
    unsafe extern "C" fn(UserData, EngineStringView, *mut EngineStringView, *mut u8) -> u8;

/// Host entry points and shared context. Keep all callbacks callable until engine destruction and prevent unwinding across the ABI.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineHostCallbacks {
    /// Caller-owned context passed to each callback.
    pub user_data: UserData,

    /// Reads the named model property.
    pub get_property: unsafe extern "C" fn(UserData, u64, EngineStringView, *mut EngineValue) -> u8,

    /// Assigns a value to the named model property.
    pub set_property:
        unsafe extern "C" fn(UserData, u64, EngineStringView, *const EngineValue) -> u8,

    /// Writes whether the command accepts this argument.
    pub can_execute: unsafe extern "C" fn(UserData, u64, *const EngineValue, *mut u8) -> u8,

    /// Invokes the command. Event and document are null for an invocation without a DOM event.
    pub execute: unsafe extern "C" fn(
        UserData,
        u64,
        *const EngineValue,
        *mut EngineEvent,
        *mut EngineDocument,
    ) -> u8,

    /// Converts a binding value using the named converter.
    pub convert: unsafe extern "C" fn(
        UserData,
        EngineStringView,
        *const EngineValue,
        *mut EngineValue,
    ) -> u8,

    /// Writes the collection length, or -1 for a noncollection model.
    pub list_length: unsafe extern "C" fn(UserData, u64, *mut i64) -> u8,

    /// Writes the item at a zero-based index.
    pub list_item: unsafe extern "C" fn(UserData, u64, u64, *mut EngineValue) -> u8,

    /// Formats a model object as UTF-8.
    pub display: unsafe extern "C" fn(UserData, u64, *mut EngineStringView) -> u8,

    /// Compares two model objects using host equality.
    pub equals: unsafe extern "C" fn(UserData, u64, u64, *mut u8) -> u8,

    /// Writes the component model, or a null value for an unregistered tag.
    pub create_component: unsafe extern "C" fn(
        UserData,
        EngineStringView,
        *const EngineAttribute,
        usize,
        *mut EngineValue,
    ) -> u8,

    /// Acquires one reference to the host object.
    pub retain: unsafe extern "C" fn(UserData, u64),

    /// Releases one acquired reference.
    pub release: unsafe extern "C" fn(UserData, u64),

    /// Supplies the UTF-8 explanation for a failed host callback.
    pub error_message: ErrorMessage,

    /// Supplies resource bytes and a separate presence flag. Empty resources can be present.
    pub load_resource: LoadResource,

    /// Receives a diagnostic borrowed for this callback.
    pub report: unsafe extern "C" fn(UserData, *const NativeDiagnostic),

    /// Handles a wake request on the engine thread.
    pub dispatch_posted: unsafe extern "C" fn(UserData),

    /// Reports a lifecycle transition, state update or close decision on the engine thread.
    pub window_event:
        unsafe extern "C" fn(UserData, u64, u32, EngineStringView, f64, f64, u32, u64),
}

const EMPTY: EngineStringView = EngineStringView {
    data: ptr::null(),
    length: 0,
};

const NULL: EngineValue = EngineValue {
    kind: DOMLEAF_VALUE_NULL,
    boolean: 0,
    integer: 0,
    number: 0.0,
    text: EMPTY,
    object: 0,
};

fn copy(view: EngineStringView) -> Result<String, String> {
    unsafe { read_text(view) }.map_err(|error| error.message)
}

fn check(callbacks: &EngineHostCallbacks, status: u8) -> Result<(), String> {
    if status == 1 {
        return Ok(());
    }
    Err(callback_error(callbacks.user_data, callbacks.error_message))
}

fn callback_error(context: UserData, error_message: ErrorMessage) -> String {
    let mut message = EMPTY;
    unsafe { error_message(context, &mut message) };
    match copy(message) {
        Ok(text) if !text.is_empty() => text,
        _ => "the application callback failed".to_owned(),
    }
}

/// Borrowed diagnostic delivered to the host. Copy any strings retained after the callback.
#[repr(C)]
pub struct NativeDiagnostic {
    /// Category of the reported condition.
    pub code: u32,

    /// Diagnostic severity.
    pub severity: u32,

    /// Human-readable description.
    pub message: EngineStringView,

    /// Resource address, when known.
    pub resource_uri: EngineStringView,

    /// Address of the component definition, when known.
    pub component_uri: EngineStringView,

    /// Binding expression associated with the diagnostic.
    pub binding_expression: EngineStringView,

    /// Model property involved, when known.
    pub property_path: EngineStringView,

    /// Associated window identifier, or zero when absent.
    pub window_id: u64,

    /// Associated operation identifier, or zero when absent.
    pub operation_id: u64,

    /// Platform error number when the presence flag is set.
    pub native_error_code: i64,

    /// Nonzero if a native error number is available.
    pub has_native_error: u8,
}

pub(crate) struct NativeModelHost {
    this: Weak<NativeModelHost>,
    lifetime: Arc<()>,
    pub(crate) callbacks: EngineHostCallbacks,
}

impl NativeModelHost {
    pub(crate) fn new(callbacks: EngineHostCallbacks) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            lifetime: Arc::new(()),
            callbacks,
        })
    }

    pub(crate) fn loader(&self) -> NativeLoader {
        NativeLoader {
            owner: thread::current().id(),
            lifetime: Arc::downgrade(&self.lifetime),
            context: self.callbacks.user_data,
            load: self.callbacks.load_resource,
            error_message: self.callbacks.error_message,
        }
    }

    pub(crate) fn object(&self, id: u64) -> Value {
        let host: Rc<dyn ModelHost> = self.this.upgrade().expect("the host is alive");
        Value::Object(ObjectRef::adopt(id, host))
    }

    fn input(value: &Value) -> EngineValue {
        match value {
            Value::Null => NULL,
            Value::Bool(value) => EngineValue {
                kind: DOMLEAF_VALUE_BOOL,
                boolean: u8::from(*value),
                ..NULL
            },
            Value::Int(value) => EngineValue {
                kind: DOMLEAF_VALUE_INT,
                integer: *value,
                ..NULL
            },
            Value::Float(value) => EngineValue {
                kind: DOMLEAF_VALUE_FLOAT,
                number: *value,
                ..NULL
            },
            Value::Text(text) => EngineValue {
                kind: DOMLEAF_VALUE_TEXT,
                text: string_view(text),
                ..NULL
            },
            Value::Object(object) => EngineValue {
                kind: DOMLEAF_VALUE_OBJECT,
                object: object.id(),
                ..NULL
            },
        }
    }

    fn output(&self, value: EngineValue) -> Result<Value, String> {
        Ok(match value.kind {
            DOMLEAF_VALUE_NULL => Value::Null,
            DOMLEAF_VALUE_BOOL => Value::Bool(value.boolean != 0),
            DOMLEAF_VALUE_INT => Value::Int(value.integer),
            DOMLEAF_VALUE_FLOAT => Value::Float(value.number),
            DOMLEAF_VALUE_TEXT => Value::Text(copy(value.text)?),
            DOMLEAF_VALUE_OBJECT if value.object != 0 => self.object(value.object),
            kind => return Err(format!("the application returned value kind {kind}")),
        })
    }
}

impl ModelHost for NativeModelHost {
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String> {
        let callbacks = &self.callbacks;
        let mut result = NULL;
        let status = unsafe {
            (callbacks.get_property)(callbacks.user_data, object, string_view(name), &mut result)
        };
        check(callbacks, status)?;
        self.output(result)
    }

    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String> {
        let callbacks = &self.callbacks;
        let value = Self::input(value);
        let status = unsafe {
            (callbacks.set_property)(callbacks.user_data, object, string_view(name), &value)
        };
        check(callbacks, status)
    }

    fn can_execute(&self, command: u64, parameter: &Value) -> Result<bool, String> {
        let callbacks = &self.callbacks;
        let parameter = Self::input(parameter);
        let mut result = 0;
        let status = unsafe {
            (callbacks.can_execute)(callbacks.user_data, command, &parameter, &mut result)
        };
        check(callbacks, status)?;
        Ok(result != 0)
    }

    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String> {
        let callbacks = &self.callbacks;
        let parameter = Self::input(parameter);
        let status = unsafe {
            (callbacks.execute)(
                callbacks.user_data,
                command,
                &parameter,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        check(callbacks, status)
    }

    fn execute_event(
        &self,
        command: u64,
        parameter: &Value,
        event: &mut Event,
        document: &mut DomAccess<'_>,
    ) -> Result<(), String> {
        let callbacks = &self.callbacks;
        let parameter = Self::input(parameter);
        let mut native_event = EngineEvent::new(event);
        let status = crate::dom::with_document(document, |document| unsafe {
            (callbacks.execute)(
                callbacks.user_data,
                command,
                &parameter,
                &mut native_event,
                document,
            )
        });
        if event.cancelable && native_event.default_prevented != 0 {
            event.default_prevented = true;
        }
        check(callbacks, status)
    }

    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String> {
        let callbacks = &self.callbacks;
        let value = Self::input(value);
        let mut result = NULL;
        let status = unsafe {
            (callbacks.convert)(
                callbacks.user_data,
                string_view(converter),
                &value,
                &mut result,
            )
        };
        check(callbacks, status)?;
        self.output(result)
    }

    fn list_length(&self, object: u64) -> Result<Option<usize>, String> {
        let callbacks = &self.callbacks;
        let mut result = -1;
        let status = unsafe { (callbacks.list_length)(callbacks.user_data, object, &mut result) };
        check(callbacks, status)?;
        Ok(usize::try_from(result).ok())
    }

    fn list_item(&self, object: u64, index: usize) -> Result<Value, String> {
        let callbacks = &self.callbacks;
        let mut result = NULL;
        let status = unsafe {
            (callbacks.list_item)(callbacks.user_data, object, index as u64, &mut result)
        };
        check(callbacks, status)?;
        self.output(result)
    }

    fn display(&self, object: u64) -> Result<String, String> {
        let callbacks = &self.callbacks;
        let mut result = EMPTY;
        let status = unsafe { (callbacks.display)(callbacks.user_data, object, &mut result) };
        check(callbacks, status)?;
        copy(result)
    }

    fn equals(&self, left: u64, right: u64) -> Result<bool, String> {
        let callbacks = &self.callbacks;
        let mut result = 0;
        let status = unsafe { (callbacks.equals)(callbacks.user_data, left, right, &mut result) };
        check(callbacks, status)?;
        Ok(result != 0)
    }

    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String> {
        let callbacks = &self.callbacks;
        let attributes: Vec<EngineAttribute> = attributes
            .iter()
            .map(|(name, value)| EngineAttribute {
                name: string_view(name),
                value: string_view(value),
            })
            .collect();
        let mut result = NULL;
        let status = unsafe {
            (callbacks.create_component)(
                callbacks.user_data,
                string_view(tag),
                attributes.as_ptr(),
                attributes.len(),
                &mut result,
            )
        };
        check(callbacks, status)?;
        match self.output(result)? {
            Value::Null => Ok(None),
            value => Ok(Some(value)),
        }
    }

    fn retain(&self, object: u64) {
        unsafe { (self.callbacks.retain)(self.callbacks.user_data, object) };
    }

    fn release(&self, object: u64) {
        unsafe { (self.callbacks.release)(self.callbacks.user_data, object) };
    }

    fn report(&self, problem: &domleaf_core::Diagnostic) {
        let view = |value: &Option<String>| string_view(value.as_deref().unwrap_or(""));
        let diagnostic = NativeDiagnostic {
            code: problem.code as u32,
            severity: 3,
            message: string_view(&problem.message),
            resource_uri: view(&problem.resource),
            component_uri: view(&problem.component),
            binding_expression: view(&problem.expression),
            property_path: view(&problem.property),
            window_id: problem.window.unwrap_or(0),
            operation_id: problem.operation.unwrap_or(0),
            native_error_code: problem.native_error.unwrap_or(0),
            has_native_error: u8::from(problem.native_error.is_some()),
        };
        unsafe { (self.callbacks.report)(self.callbacks.user_data, &diagnostic) };
    }
}

pub(crate) struct NativeLoader {
    owner: ThreadId,
    lifetime: SyncWeak<()>,
    context: UserData,
    load: LoadResource,
    error_message: ErrorMessage,
}

unsafe impl Send for NativeLoader {}
unsafe impl Sync for NativeLoader {}

impl ResourceLoader for NativeLoader {
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
        if thread::current().id() != self.owner {
            return Err("Resource callbacks require the engine thread.".to_owned());
        }
        if self.lifetime.upgrade().is_none() {
            return Err("The resource provider has been released.".to_owned());
        }
        let mut bytes = EMPTY;
        let mut found = 0;
        let status = unsafe { (self.load)(self.context, string_view(uri), &mut bytes, &mut found) };
        if status != 1 {
            return Err(callback_error(self.context, self.error_message));
        }
        if found == 0 {
            return Ok(None);
        }
        let data =
            unsafe { read_slice(bytes.data, bytes.length) }.map_err(|error| error.message)?;
        Ok(Some(data.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn resource_callbacks_require_a_live_host_on_its_owner_thread() {
        unsafe extern "C" fn load(
            context: UserData,
            _: EngineStringView,
            _: *mut EngineStringView,
            _: *mut u8,
        ) -> u8 {
            unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::Relaxed);
            1
        }
        unsafe extern "C" fn error(_: UserData, _: *mut EngineStringView) {}

        let calls = AtomicUsize::new(0);
        let lifetime = Arc::new(());
        let loader = NativeLoader {
            owner: thread::current().id(),
            lifetime: Arc::downgrade(&lifetime),
            context: ptr::from_ref(&calls).cast_mut().cast(),
            load,
            error_message: error,
        };
        assert_eq!(loader.load("memory:/test"), Ok(None));
        thread::scope(|scope| {
            assert!(
                scope
                    .spawn(|| loader.load("memory:/test"))
                    .join()
                    .unwrap()
                    .is_err()
            );
        });
        drop(lifetime);
        assert!(loader.load("memory:/test").is_err());
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }
}
