use std::fmt;
use std::rc::Rc;

pub trait ModelHost {
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String>;
    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String>;
    fn can_execute(&self, command: u64, parameter: &Value) -> Result<bool, String>;
    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String>;
    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String>;
    fn list_length(&self, object: u64) -> Result<Option<usize>, String>;
    fn list_item(&self, object: u64, index: usize) -> Result<Value, String>;
    fn display(&self, object: u64) -> Result<String, String>;
    fn equals(&self, left: u64, right: u64) -> Result<bool, String>;
    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String>;
    fn retain(&self, object: u64);
    fn release(&self, object: u64);
    fn report(&self, problem: &str);
}

pub struct ObjectRef {
    id: u64,
    host: Rc<dyn ModelHost>,
}

impl ObjectRef {
    #[must_use]
    pub fn adopt(id: u64, host: Rc<dyn ModelHost>) -> Self {
        Self { id, host }
    }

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
