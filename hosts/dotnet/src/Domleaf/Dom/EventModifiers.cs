namespace Domleaf.Dom;

/// <summary>
/// Modifier keys and lock states recorded for the event.
/// </summary>
[Flags]
public enum EventModifiers : uint
{
    /// <summary>
    /// No value is set.
    /// </summary>
    None = 0,

    /// <summary>
    /// The Shift key is active.
    /// </summary>
    Shift = 1,

    /// <summary>
    /// The Control key is active.
    /// </summary>
    Control = 2,

    /// <summary>
    /// The Alt key is active.
    /// </summary>
    Alt = 4,

    /// <summary>
    /// The platform Meta key is active.
    /// </summary>
    Meta = 8,

    /// <summary>
    /// Caps Lock is on.
    /// </summary>
    CapsLock = 16,

    /// <summary>
    /// Num Lock is on.
    /// </summary>
    NumLock = 32,

    /// <summary>
    /// The Alt Graph modifier is active.
    /// </summary>
    AltGraph = 64,
}
