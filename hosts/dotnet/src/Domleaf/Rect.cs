namespace Domleaf;

/// <summary>
/// A rectangle in CSS pixels.
/// </summary>
/// <param name="X">Horizontal coordinate in CSS pixels.</param>
/// <param name="Y">Vertical coordinate in CSS pixels.</param>
/// <param name="Width">Horizontal extent in CSS pixels.</param>
/// <param name="Height">Vertical extent in CSS pixels.</param>
public readonly record struct Rect(
    double X,
    double Y,
    double Width,
    double Height);