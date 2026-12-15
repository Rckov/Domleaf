/// Stable categories shared by the SDKs and the native engine.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticCode {
    /// The document contains invalid markup.
    InvalidMarkup = 1,

    /// A binding names a property that the model does not expose.
    MissingProperty,

    /// Reading a bound value failed.
    BindingReadFailed,

    /// Writing a bound value failed.
    BindingWriteFailed,

    /// Converting a bound value failed.
    ConversionFailed,

    /// The requested resource was absent.
    ResourceMissing,

    /// The resource provider reported an error.
    ResourceFailed,

    /// A command failed during evaluation or execution.
    CommandFailed,

    /// The requested platform service is unavailable.
    PlatformUnavailable,

    /// The platform service reported a failure.
    PlatformFailed,

    /// The operation is invalid in the current context.
    InvalidOperation,

    /// The caller used a thread-affine operation from another thread.
    WrongThread,

    /// The engine encountered an internal error.
    InternalFailure,
}

/// A diagnostic with owned message and context strings.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    /// Category of the reported condition.
    pub code: DiagnosticCode,

    /// Human-readable description.
    pub message: String,

    /// Window associated with this diagnostic.
    pub window: Option<u64>,

    /// Address of the resource being processed.
    pub resource: Option<String>,

    /// Address of the component definition.
    pub component: Option<String>,

    /// Binding expression that raised the diagnostic.
    pub expression: Option<String>,

    /// Model property associated with the diagnostic.
    pub property: Option<String>,

    /// Operation associated with the diagnostic.
    pub operation: Option<u64>,

    /// Error code supplied by the platform.
    pub native_error: Option<i64>,
}

impl Diagnostic {
    /// Creates a diagnostic with a category and message. Context fields are initially absent.
    pub fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            window: None,
            resource: None,
            component: None,
            expression: None,
            property: None,
            operation: None,
            native_error: None,
        }
    }
}
