namespace Domleaf.Windowing;

public enum WindowState { Normal, Minimized, Maximized }

/// <summary>Initial settings copied when an application accepts a window. Sizes are CSS pixels.
/// The owner, if specified, must be open in the same application.</summary>
public sealed class WindowOptions
{
    public required string Page { get; init; }
    public object? DataContext { get; init; }
    public string Title { get; init; } = string.Empty;
    public Size ClientSize { get; init; } = new(960, 640);
    public Size MinClientSize { get; init; }
    public WindowChrome Chrome { get; init; } = WindowChrome.Native;
    public bool Resizable { get; init; } = true;
    public WindowState InitialState { get; init; }
    public Window? Owner { get; init; }
    /// <summary>Local Windows .ico path, or null for the application default.</summary>
    public string? IconPath { get; init; }
}
