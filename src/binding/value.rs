use std::fmt;
use std::rc::Rc;

/// Access to the application objects that bindings read, write and call.
///
/// Objects are identified by nonzero ids chosen by the host. Every `Value::Object` that the host
/// returns carries one reference that the core releases with [`ModelHost::release`]; the core
/// takes further references with [`ModelHost::retain`]. Errors are short English messages that
/// the core reports as binding diagnostics.
pub trait ModelHost {
    /// Reads a property. For collections the host also answers `Count`.
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String>;
    /// Writes a property from a two-way binding, converting the value to the property type.
    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String>;
    /// Reports whether a command object can run with the parameter.
    fn can_execute(&self, command: u64, parameter: &Value) -> Result<bool, String>;
    /// Runs a command object with the parameter.
    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String>;
    /// Applies a named converter.
    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String>;
    /// Returns the item count of a collection object, or `None` when it is not a collection.
    fn list_length(&self, object: u64) -> Result<Option<usize>, String>;
    /// Returns one item of a collection object.
    fn list_item(&self, object: u64, index: usize) -> Result<Value, String>;
    /// Returns the text an object shows in the page.
    fn display(&self, object: u64) -> Result<String, String>;
    /// Compares two different object ids by the host equality rules.
    fn equals(&self, left: u64, right: u64) -> Result<bool, String>;
    /// Creates the model of a component element, or returns `None` when no factory exists.
    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String>;
    /// Adds one reference to an object.
    fn retain(&self, object: u64);
    /// Drops one reference to an object.
    fn release(&self, object: u64);
}

/// A counted reference to a host object.
pub struct ObjectRef {
    id: u64,
    host: Rc<dyn ModelHost>,
}

impl ObjectRef {
    /// Takes over a reference that the host already counted for the caller.
    #[must_use]
    pub fn adopt(id: u64, host: Rc<dyn ModelHost>) -> Self {
        Self { id, host }
    }

    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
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

/// A value read from the model, produced by an expression, or written back to the model.
#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Object(ObjectRef),
}

impl Value {
    /// The truth of a value: null, false, empty text and numeric zero are false.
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

    /// Compares values; numbers compare by value across integer and floating point.
    pub(crate) fn equals(&self, other: &Self) -> Result<bool, String> {
        Ok(match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Int(left), Self::Int(right)) => left == right,
            (Self::Int(left), Self::Float(right)) => (*left as f64) == *right,
            (Self::Float(left), Self::Int(right)) => *left == (*right as f64),
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::Text(left), Self::Text(right)) => left == right,
            (Self::Object(left), Self::Object(right)) => {
                left.id == right.id || left.host.equals(left.id, right.id)?
            }
            _ => false,
        })
    }

    /// Appends the text a value shows in the page: nothing for null, `true` or `false` for
    /// booleans, the shortest round-trip form for numbers, and the host text for objects.
    pub(crate) fn append_display(&self, output: &mut String) -> Result<(), String> {
        use std::fmt::Write;
        match self {
            Self::Null => {}
            Self::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
            Self::Int(value) => {
                // Writing into a String cannot fail.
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

    /// The object id of an object value.
    pub(crate) fn object_id(&self) -> Option<u64> {
        match self {
            Self::Object(object) => Some(object.id),
            _ => None,
        }
    }
}
