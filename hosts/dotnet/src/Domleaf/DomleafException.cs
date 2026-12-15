namespace Domleaf;

/// <summary>
/// The engine refused or failed a call.
/// </summary>
public sealed class DomleafException : Exception
{
    internal DomleafException(
        DomleafErrorCode code,
        string? message,
        long? nativeErrorCode = null,
        Exception? innerException = null) : base(message, innerException)
    {
        Code = code;
        NativeErrorCode = nativeErrorCode;
    }

    /// <summary>
    /// Creates an internal failure with the default exception message.
    /// </summary>
    public DomleafException() : this(DomleafErrorCode.InternalFailure, null)
    {
    }

    /// <summary>
    /// Creates an internal failure with a message.
    /// </summary>
    /// <param name="message">The failure message, or <see langword="null"/> to use the default message.</param>
    public DomleafException(string? message) : this(DomleafErrorCode.InternalFailure, message)
    {
    }

    /// <summary>
    /// Creates an internal failure with a message and an optional cause.
    /// </summary>
    /// <param name="message">The failure message, or <see langword="null"/> to use the default message.</param>
    /// <param name="innerException">The exception that caused the failure, if any.</param>
    public DomleafException(string? message, Exception? innerException)
        : this(DomleafErrorCode.InternalFailure, message, innerException: innerException)
    {
    }

    /// <summary>
    /// SDK category for the failure.
    /// </summary>
    public DomleafErrorCode Code
    {
        get;
    }

    /// <summary>
    /// The backend's original error number, when supplied by the platform.
    /// </summary>
    public long? NativeErrorCode
    {
        get;
    }
}