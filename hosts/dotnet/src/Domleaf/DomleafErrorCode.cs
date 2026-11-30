namespace Domleaf;

/// <summary>
/// Identifies an SDK failure independently of the platform's native error number.
/// </summary>
public enum DomleafErrorCode : uint
{
    /// <summary>
    /// An argument is outside the operation's contract.
    /// </summary>
    InvalidArgument = 1,

    /// <summary>
    /// The caller used a thread-affine operation from another thread.
    /// </summary>
    WrongThread = 2,

    /// <summary>
    /// The operation is unavailable in the current state.
    /// </summary>
    InvalidState = 3,

    /// <summary>
    /// The resource has been released.
    /// </summary>
    Disposed = 4,

    /// <summary>
    /// The requested operation is unavailable.
    /// </summary>
    Unsupported = 5,

    /// <summary>
    /// The platform cannot honor a requested option.
    /// </summary>
    UnsupportedOption = 6,

    /// <summary>
    /// The provider denied access.
    /// </summary>
    AccessDenied = 7,

    /// <summary>
    /// The requested resource does not exist.
    /// </summary>
    NotFound = 8,

    /// <summary>
    /// The operation required a new item, but an item already exists.
    /// </summary>
    AlreadyExists = 9,

    /// <summary>
    /// A stream or storage operation failed.
    /// </summary>
    IoFailure = 10,

    /// <summary>
    /// A platform call failed.
    /// </summary>
    PlatformFailure = 11,

    /// <summary>
    /// The loaded native library implements an incompatible ABI.
    /// </summary>
    AbiMismatch = 12,

    /// <summary>
    /// The engine encountered an internal error.
    /// </summary>
    InternalFailure = 13,
}
