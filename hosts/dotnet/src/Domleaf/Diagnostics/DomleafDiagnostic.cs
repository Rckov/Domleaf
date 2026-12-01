namespace Domleaf.Diagnostics;

/// <summary>
/// Category assigned to a diagnostic.
/// </summary>
public enum DiagnosticCode : uint
{
    /// <summary>
    /// The document contains invalid markup.
    /// </summary>
    InvalidMarkup = 1,

    /// <summary>
    /// A binding names a property that the model does not expose.
    /// </summary>
    MissingProperty = 2,

    /// <summary>
    /// Reading a bound value failed.
    /// </summary>
    BindingReadFailed = 3,

    /// <summary>
    /// Writing a bound value failed.
    /// </summary>
    BindingWriteFailed = 4,

    /// <summary>
    /// Converting a bound value failed.
    /// </summary>
    ConversionFailed = 5,

    /// <summary>
    /// The requested resource was absent.
    /// </summary>
    ResourceMissing = 6,

    /// <summary>
    /// The resource provider reported an error.
    /// </summary>
    ResourceFailed = 7,

    /// <summary>
    /// A command failed during evaluation or execution.
    /// </summary>
    CommandFailed = 8,

    /// <summary>
    /// The requested platform service is unavailable.
    /// </summary>
    PlatformUnavailable = 9,

    /// <summary>
    /// The platform service reported a failure.
    /// </summary>
    PlatformFailed = 10,

    /// <summary>
    /// The operation is invalid in the current context.
    /// </summary>
    InvalidOperation = 11,

    /// <summary>
    /// The caller used a thread-affine operation from another thread.
    /// </summary>
    WrongThread = 12,

    /// <summary>
    /// The engine encountered an internal error.
    /// </summary>
    InternalFailure = 13,
}

/// <summary>
/// Importance assigned to a diagnostic.
/// </summary>
public enum DiagnosticSeverity : uint
{
    /// <summary>
    /// An informational message.
    /// </summary>
    Information = 1,

    /// <summary>
    /// A condition that may require attention.
    /// </summary>
    Warning = 2,

    /// <summary>
    /// An operation failed.
    /// </summary>
    Error = 3
}

/// <summary>
/// An owned diagnostic snapshot. OriginalException preserves host exception details when available.
/// </summary>
/// <param name="Code">Category of the reported condition.</param>
/// <param name="Severity">Importance of the diagnostic.</param>
/// <param name="Message">Human-readable description.</param>
/// <param name="WindowId">Associated window identifier, if known.</param>
/// <param name="ResourceUri">Address of the resource being processed, if known.</param>
/// <param name="ComponentUri">Address of the component definition, if known.</param>
/// <param name="BindingExpression">Markup expression associated with the diagnostic, if known.</param>
/// <param name="PropertyPath">Model property involved, if known.</param>
/// <param name="OperationId">Associated operation identifier, if known.</param>
/// <param name="NativeErrorCode">Platform error number, if supplied.</param>
/// <param name="OriginalException">Original managed exception, when available.</param>
public sealed record DomleafDiagnostic(
    DiagnosticCode Code,
    DiagnosticSeverity Severity,
    string Message,
    ulong? WindowId = null,
    string? ResourceUri = null,
    string? ComponentUri = null,
    string? BindingExpression = null,
    string? PropertyPath = null,
    ulong? OperationId = null,
    long? NativeErrorCode = null,
    Exception? OriginalException = null)
{
    /// <summary>
    /// Formats the diagnostic for display.
    /// </summary>
    /// <returns>Display text for this diagnostic, including the original exception when available.</returns>
    public override string ToString()
    {
        return $"{Severity} {Code} {ResourceUri} {BindingExpression}: {OriginalException?.ToString() ?? Message}";
    }
}