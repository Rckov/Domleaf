namespace Domleaf;

/// <summary>
/// Why the engine refused or failed a call.
/// </summary>
public enum DomleafStatus : uint
{
    InvalidArgument = 1,

    /// <summary>
    /// The call came from a thread other than the UI thread.
    /// </summary>
    WrongThread = 2,

    Failure = 3,

    /// <summary>
    /// An internal error of the engine; the message loop has ended.
    /// </summary>
    Panic = 4,
}