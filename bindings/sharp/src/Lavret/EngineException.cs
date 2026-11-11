namespace Lavret;

/// <summary>
/// The engine refused or failed a call.
/// </summary>
public sealed class EngineException(uint status, string message) : Exception(message)
{
    /// <summary>
    /// The <c>ENGINE_STATUS_*</c> value from <c>engine.h</c>.
    /// </summary>
    public uint Status { get; } = status;
}