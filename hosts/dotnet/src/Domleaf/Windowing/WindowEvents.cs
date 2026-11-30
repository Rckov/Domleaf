namespace Domleaf.Windowing;

/// <summary>
/// OS-confirmed client sizes in CSS pixels.
/// </summary>
/// <param name="previous">Value before the change.</param>
/// <param name="current">Value after the change.</param>
public sealed class SizeChangedEventArgs(Size previous, Size current) : EventArgs
{
    /// <summary>
    /// Value before the change.
    /// </summary>
    public Size Previous { get; } = previous;

    /// <summary>
    /// Value after the change.
    /// </summary>
    public Size Current { get; } = current;
}

/// <summary>
/// OS-confirmed states before and after a window transition.
/// </summary>
/// <param name="previous">Value before the change.</param>
/// <param name="current">Value after the change.</param>
public sealed class StateChangedEventArgs(WindowState previous, WindowState current) : EventArgs
{
    /// <summary>
    /// Value before the change.
    /// </summary>
    public WindowState Previous { get; } = previous;

    /// <summary>
    /// Value after the change.
    /// </summary>
    public WindowState Current { get; } = current;
}
