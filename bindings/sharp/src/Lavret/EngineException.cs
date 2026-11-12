namespace Lavret;

/// <summary>
/// The engine refused or failed a call.
/// </summary>
public sealed class EngineException : Exception
{
    internal EngineException(EngineStatus status, string message)
        : base(message)
    {
        Status = status;
    }

    public EngineStatus Status { get; }
}