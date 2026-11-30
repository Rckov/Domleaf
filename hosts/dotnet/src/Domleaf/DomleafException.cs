namespace Domleaf;

/// <summary>
/// The engine refused or failed a call.
/// </summary>
public sealed class DomleafException : Exception
{
    internal DomleafException(DomleafErrorCode code, string message, long? nativeErrorCode = null,
                              Exception? innerException = null) : base(message, innerException)
    {
        Code = code;
        NativeErrorCode = nativeErrorCode;
    }

    /// <summary>
    /// SDK category for the failure.
    /// </summary>
    public DomleafErrorCode Code { get; }

    /// <summary>
    /// The backend's original error number, when supplied by the platform.
    /// </summary>
    public long? NativeErrorCode { get; }
}
