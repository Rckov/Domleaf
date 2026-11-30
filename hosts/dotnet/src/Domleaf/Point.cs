namespace Domleaf;

/// <summary>
/// A position in CSS pixels.
/// </summary>
/// <param name="X">Horizontal coordinate in CSS pixels.</param>
/// <param name="Y">Vertical coordinate in CSS pixels.</param>
public readonly record struct Point(double X, double Y);
