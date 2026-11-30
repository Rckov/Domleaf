namespace Domleaf.Dom;

/// <summary>
/// Units for wheel deltas.
/// </summary>
public enum ScrollDeltaMode : uint
{
    /// <summary>
    /// Wheel deltas are measured in pixels.
    /// </summary>
    Pixels,

    /// <summary>
    /// Wheel deltas are measured in lines.
    /// </summary>
    Lines,
}
