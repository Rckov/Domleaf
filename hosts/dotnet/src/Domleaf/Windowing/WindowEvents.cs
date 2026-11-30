namespace Domleaf.Windowing;

/// <summary>OS-confirmed client sizes in CSS pixels.</summary>
public sealed class SizeChangedEventArgs(Size previous, Size current) : EventArgs
{
    public Size Previous { get; } = previous;
    public Size Current { get; } = current;
}

/// <summary>OS-confirmed states before and after a window transition.</summary>
public sealed class StateChangedEventArgs(WindowState previous, WindowState current) : EventArgs
{
    public WindowState Previous { get; } = previous;
    public WindowState Current { get; } = current;
}
