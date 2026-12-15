use std::fmt;
use std::rc::Rc;

use crate::{DomAccess, Event};

/// The application side of a page: its model objects, commands, converters and components.
///
/// Every method runs on the thread that owns the page and never nests. Objects are nonzero ids
/// chosen by the application. Every [`Value::Object`] a method returns carries one reference that
/// the page releases with [`ModelHost::release`]; the page takes further references with
/// [`ModelHost::retain`]. An `Err` is reported as a problem of the binding that made the call.
pub trait ModelHost {
    /// Reads a named property.
    ///
    /// # Errors
    /// The host cannot read the property or the name is unknown.
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String>;

    /// Writes a value from a two-way binding to a named property.
    ///
    /// # Errors
    /// The host cannot write or convert the value.
    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String>;

    /// Checks whether a command accepts the current argument.
    ///
    /// # Errors
    /// The host cannot evaluate command availability.
    fn can_execute(&self, command: u64, parameter: &Value) -> Result<bool, String>;

    /// Invokes the command with its binding argument.
    ///
    /// # Errors
    /// The command fails or requires an event.
    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String>;

    /// Invokes a command with callback-scoped event and DOM access. The default implementation delegates to [`execute`](Self::execute).
    ///
    /// # Errors
    /// The command fails.
    fn execute_event(
        &self,
        command: u64,
        parameter: &Value,
        _event: &mut Event,
        _document: &mut DomAccess<'_>,
    ) -> Result<(), String> {
        self.execute(command, parameter)
    }

    /// Applies a named converter to a binding value.
    ///
    /// # Errors
    /// The converter is unavailable or rejects the value.
    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String>;

    /// Returns the item count, or `None` for a noncollection model.
    ///
    /// # Errors
    /// The host cannot read the collection length.
    fn list_length(&self, object: u64) -> Result<Option<usize>, String>;

    /// Reads the item at a zero-based index.
    ///
    /// # Errors
    /// The host cannot supply the item.
    fn list_item(&self, object: u64, index: usize) -> Result<Value, String>;

    /// Formats an object for text bindings.
    ///
    /// # Errors
    /// The host cannot format the object.
    fn display(&self, object: u64) -> Result<String, String>;

    /// Compares distinct object identifiers using host equality.
    ///
    /// # Errors
    /// The host cannot compare the objects.
    fn equals(&self, left: u64, right: u64) -> Result<bool, String>;

    /// Creates the model for a component tag using its initial attributes. An unregistered tag yields `None`.
    ///
    /// # Errors
    /// The component factory fails.
    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String>;

    /// Acquires one reference to a host object.
    fn retain(&self, object: u64);

    /// Releases one reference previously owned by the engine.
    fn release(&self, object: u64);

    /// Delivers a diagnostic with the available page and binding context.
    fn report(&self, problem: &crate::Diagnostic);
}

/// One counted reference to an application object, released when dropped.
pub struct ObjectRef {
    id: u64,
    host: Rc<dyn ModelHost>,
}

impl ObjectRef {
    /// Takes over a reference the application already counted, without calling `retain`.
    #[must_use]
    pub fn adopt(id: u64, host: Rc<dyn ModelHost>) -> Self {
        Self { id, host }
    }

    /// Returns the identifier assigned by the host.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn host(&self) -> &dyn ModelHost {
        &*self.host
    }
}

impl Clone for ObjectRef {
    fn clone(&self) -> Self {
        self.host.retain(self.id);
        Self {
            id: self.id,
            host: Rc::clone(&self.host),
        }
    }
}

impl Drop for ObjectRef {
    fn drop(&mut self) {
        self.host.release(self.id);
    }
}

impl fmt::Debug for ObjectRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ObjectRef({})", self.id)
    }
}

/// A value exchanged between a page and the application.
#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    /// An absent binding value.
    Null,

    /// A boolean value.
    Bool(bool),

    /// A signed integer.
    Int(i64),

    /// A floating-point number.
    Float(f64),

    /// Owned UTF-8 text.
    Text(String),

    /// A counted reference to a host model.
    Object(ObjectRef),
}

impl Value {
    pub(crate) fn is_true(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0,
            Self::Text(value) => !value.is_empty(),
            Self::Object(_) => true,
        }
    }

    pub(crate) fn equals(&self, other: &Self) -> Result<bool, String> {
        Ok(match (self, other) {
            (Self::Int(integer), Self::Float(number))
            | (Self::Float(number), Self::Int(integer)) => {
                number.fract() == 0.0 && *number as i128 == i128::from(*integer)
            }
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::Object(left), Self::Object(right)) => {
                left.id == right.id || left.host.equals(left.id, right.id)?
            }
            (Self::Object(object), Self::Text(text)) | (Self::Text(text), Self::Object(object)) => {
                object.host.display(object.id)? == *text
            }
            (left, right) => left.is_identical(right),
        })
    }

    pub(crate) fn is_identical(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Int(left), Self::Int(right)) => left == right,
            (Self::Float(left), Self::Float(right)) => left.to_bits() == right.to_bits(),
            (Self::Text(left), Self::Text(right)) => left == right,
            (Self::Object(left), Self::Object(right)) => left.id == right.id,
            _ => false,
        }
    }

    pub(crate) fn append_display(&self, output: &mut String) -> Result<(), String> {
        use std::fmt::Write;
        match self {
            Self::Null => {}
            Self::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
            Self::Int(value) => {
                let _ = write!(output, "{value}");
            }
            Self::Float(value) => {
                let _ = write!(output, "{value}");
            }
            Self::Text(value) => output.push_str(value),
            Self::Object(object) => output.push_str(&object.host.display(object.id)?),
        }
        Ok(())
    }

    pub(crate) fn object_id(&self) -> Option<u64> {
        match self {
            Self::Object(object) => Some(object.id),
            _ => None,
        }
    }
}
