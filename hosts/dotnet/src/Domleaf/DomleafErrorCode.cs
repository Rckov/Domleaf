namespace Domleaf;

/// <summary>Identifies an SDK failure independently of the platform's native error number.</summary>
public enum DomleafErrorCode : uint
{
    InvalidArgument = 1,
    WrongThread = 2,
    InvalidState = 3,
    Disposed = 4,
    Unsupported = 5,
    UnsupportedOption = 6,
    AccessDenied = 7,
    NotFound = 8,
    AlreadyExists = 9,
    IoFailure = 10,
    PlatformFailure = 11,
    AbiMismatch = 12,
    InternalFailure = 13,
}
