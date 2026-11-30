/// Stable categories shared by the SDKs and the native engine.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticCode {
    InvalidMarkup = 1, MissingProperty, BindingReadFailed, BindingWriteFailed, ConversionFailed,
    ResourceMissing, ResourceFailed, CommandFailed, PlatformUnavailable, PlatformFailed,
    InvalidOperation, WrongThread, InternalFailure,
}

/// A diagnostic owns its strings so pages may queue it until their current update finishes.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub message: String,
    pub window: Option<u64>,
    pub resource: Option<String>,
    pub component: Option<String>,
    pub expression: Option<String>,
    pub property: Option<String>,
    pub operation: Option<u64>,
    pub native_error: Option<i64>,
}

impl Diagnostic {
    pub fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), window: None, resource: None, component: None,
            expression: None, property: None, operation: None, native_error: None }
    }
}
