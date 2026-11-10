//! In-memory document and offscreen rendering core.

#![deny(unsafe_code)]

mod binding;
mod core;
mod diagnostics;
mod document;
mod error;
mod geometry;
mod handles;
mod input;
mod renderer;
mod resources;
mod shell;
mod upstream;

pub use binding::{ModelHost, ObjectRef, Value};
pub use core::Core;
pub use diagnostics::{Diagnostic, DiagnosticCode, DiagnosticContext, DiagnosticSeverity};
pub use document::{
    ColorScheme, CoreOptions, DocumentSource, NodeAttribute, NodeKind, NodeSnapshot,
    PowerPreference, Viewport,
};
pub use error::{CoreError, HandleError};
pub use geometry::{Point, Rect, Size};
pub use handles::{DocumentHandle, NodeHandle, RenderTargetHandle, ResourceHandle, SurfaceHandle};
pub use input::{
    InputEvent, Key, KeyLocation, Modifiers, NamedKey, PhysicalKey, PointerButton, PointerButtons,
    PointerId, PointerKind, UiEvent, UiEventData, UiEventKind,
};
pub use renderer::{RenderResult, Rgba8Readback};
pub use resources::{ResourceKind, ResourceLoader, ResourceSource};
pub use shell::{Cursor, ShellRequests};
