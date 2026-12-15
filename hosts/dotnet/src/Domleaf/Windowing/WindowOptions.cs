namespace Domleaf.Windowing;

/// <summary>
/// Presentation of the native window.
/// </summary>
public enum WindowState
{
    /// <summary>
    /// Displays the window at its restored size.
    /// </summary>
    Normal,

    /// <summary>
    /// Minimizes the window.
    /// </summary>
    Minimized,

    /// <summary>
    /// Expands the window to the available work area.
    /// </summary>
    Maximized
}

/// <summary>
/// Initial settings copied when an application accepts a window. Sizes are CSS pixels.
/// The owner, if specified, must be open in the same application.
/// </summary>
public sealed class WindowOptions
{
    /// <summary>
    /// Resource address of the window's initial document.
    /// </summary>
    public required string Page
    {
        get; init;
    }

    /// <summary>
    /// Root model used by bindings in the page.
    /// </summary>
    public object? DataContext
    {
        get; init;
    }

    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string Title { get; init; } = string.Empty;

    /// <summary>
    /// Size of the client area in CSS pixels.
    /// </summary>
    public Size ClientSize { get; init; } = new(960, 640);

    /// <summary>
    /// Smallest permitted client area in CSS pixels.
    /// </summary>
    public Size MinClientSize
    {
        get; init;
    }

    /// <summary>
    /// Window frame and title bar style.
    /// </summary>
    public WindowChrome Chrome { get; init; } = WindowChrome.Native;

    /// <summary>
    /// Whether the user can resize the window.
    /// </summary>
    public bool Resizable { get; init; } = true;

    /// <summary>
    /// Presentation requested when the window opens.
    /// </summary>
    public WindowState InitialState
    {
        get; init;
    }

    /// <summary>
    /// Owning window, or null for an independent window.
    /// </summary>
    public Window? Owner
    {
        get; init;
    }

    /// <summary>
    /// Local Windows .ico path, or null for the application default.
    /// </summary>
    public string? IconPath
    {
        get; init;
    }
}