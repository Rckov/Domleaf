//! HTML pages, callback-scoped DOM access and bindings to application models.
mod binding;
mod controls;
mod dom;
mod document;
mod diagnostics;
pub use diagnostics::{Diagnostic, DiagnosticCode};
mod events;
mod page;

pub use binding::{ModelHost, ObjectRef, Value};
pub use document::{DomAccess, DomPoint, DomRect};
pub use events::Event;
pub use page::{Page, ResourceLoader};
