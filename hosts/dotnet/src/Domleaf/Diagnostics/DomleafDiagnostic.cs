namespace Domleaf.Diagnostics;

public enum DiagnosticCode : uint
{
    InvalidMarkup = 1,
    MissingProperty = 2,
    BindingReadFailed = 3,
    BindingWriteFailed = 4,
    ConversionFailed = 5,
    ResourceMissing = 6,
    ResourceFailed = 7,
    CommandFailed = 8,
    PlatformUnavailable = 9,
    PlatformFailed = 10,
    InvalidOperation = 11,
    WrongThread = 12,
    InternalFailure = 13,
}

public enum DiagnosticSeverity : uint { Information = 1, Warning = 2, Error = 3 }

/// <summary>An owned diagnostic snapshot. OriginalException preserves host exception details when available.</summary>
public sealed record DomleafDiagnostic(DiagnosticCode Code, DiagnosticSeverity Severity, string Message,
    ulong? WindowId = null, string? ResourceUri = null, string? ComponentUri = null,
    string? BindingExpression = null, string? PropertyPath = null, ulong? OperationId = null,
    long? NativeErrorCode = null, Exception? OriginalException = null)
{
    public override string ToString() => $"{Severity} {Code} {ResourceUri} {BindingExpression}: {OriginalException?.ToString() ?? Message}";
}
