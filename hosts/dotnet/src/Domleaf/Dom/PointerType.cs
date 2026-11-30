namespace Domleaf.Dom;

/// <summary>
/// Device category reported for a pointer event.
/// </summary>
public enum PointerType : uint
{
    /// <summary>
    /// No value is set.
    /// </summary>
    None,

    /// <summary>
    /// Input from a mouse.
    /// </summary>
    Mouse,

    /// <summary>
    /// Input from a pen.
    /// </summary>
    Pen,

    /// <summary>
    /// Input from a touch surface.
    /// </summary>
    Touch,
}
