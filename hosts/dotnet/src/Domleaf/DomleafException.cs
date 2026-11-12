namespace Domleaf;

/// <summary>
/// The engine refused or failed a call.
/// </summary>
public sealed class DomleafException : Exception
{
    internal DomleafException(DomleafStatus status, string message)
        : base(message)
    {
        Status = status;
    }

    public DomleafStatus Status { get; }
}