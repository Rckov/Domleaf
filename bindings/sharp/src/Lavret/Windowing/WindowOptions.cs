namespace Lavret.Windowing;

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

    public string? IconPath { get; init; }

    public int CloseAfterMilliseconds { get; init; }
}