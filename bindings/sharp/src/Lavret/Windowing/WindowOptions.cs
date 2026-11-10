namespace Lavret.Windowing;

/// <summary>
/// How a window opens; sizes are CSS pixels and scale with the monitor.
/// </summary>
public sealed class WindowOptions
{
    public string Title { get; init; } = "Lavret";

    public int Width { get; init; } = 960;

    public int Height { get; init; } = 640;

    public int MinWidth { get; init; }

    public int MinHeight { get; init; }

    public WindowChrome Chrome { get; init; } = WindowChrome.Native;

    public bool Resizable { get; init; } = true;

    public bool StartMaximized { get; init; }

    /// <summary>
    /// The path of an <c>.ico</c> file, or null for the default icon.
    /// </summary>
    public string? IconPath { get; init; }
}