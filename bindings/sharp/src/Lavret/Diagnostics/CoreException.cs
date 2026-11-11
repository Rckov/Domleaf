namespace Lavret.Diagnostics;

/// <summary>
/// A failed engine call; <see cref="Status"/> is the <c>ENGINE_STATUS_*</c> value.
/// </summary>
public sealed class CoreException(uint status, string message) : Exception(message)
{
    public uint Status { get; } = status;
}