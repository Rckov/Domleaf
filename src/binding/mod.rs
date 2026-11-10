//! Data binding of documents to application models: placeholders, loops, events, components.

mod blueprint;
mod eval;
mod expression;
mod set;
mod value;

pub(crate) use blueprint::{EventKind, Problem};
pub(crate) use set::BindingSet;
pub use value::{ModelHost, ObjectRef, Value};
