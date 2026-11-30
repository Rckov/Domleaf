namespace Domleaf;

/// <summary>
/// A width and height in CSS pixels.
/// </summary>
/// <param name="Width">Horizontal extent in CSS pixels.</param>
/// <param name="Height">Vertical extent in CSS pixels.</param>
public readonly record struct Size(double Width, double Height);
