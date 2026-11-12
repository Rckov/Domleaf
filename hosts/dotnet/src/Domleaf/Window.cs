namespace Domleaf;

/// <summary>
/// A window that shows a page bound to a model.
/// </summary>
/// <param name="page">The path of the page in the resource provider, such as <c>Views/Main.html</c>.</param>
public sealed class Window(string page)
{
    private Application? _application;

    /// <summary>
    /// Raised after the window closed.
    /// </summary>
    public event EventHandler? Closed;

    public string Page { get; } = page;

    /// <summary>
    /// The model the page binds to, or null for a page without bindings.
    /// </summary>
    public object? DataContext { get; init; }

    public string Title { get; init; } = string.Empty;

    /// <summary>
    /// The width of the content in CSS pixels.
    /// </summary>
    public int Width { get; init; } = 960;

    /// <summary>
    /// The height of the content in CSS pixels.
    /// </summary>
    public int Height { get; init; } = 640;

    /// <summary>
    /// The smallest width of the content in CSS pixels.
    /// </summary>
    public int MinWidth { get; init; }

    /// <summary>
    /// The smallest height of the content in CSS pixels.
    /// </summary>
    public int MinHeight { get; init; }

    public WindowChrome Chrome { get; init; }

    public bool Resizable { get; init; } = true;

    public bool StartMaximized { get; init; }

    /// <summary>
    /// The path of an <c>.ico</c> file, or null for the default icon.
    /// </summary>
    public string? IconPath { get; init; }

    public bool IsOpen => _application is not null;

    internal ulong Id { get; private set; }

    /// <summary>
    /// Closes the window if it is open.
    /// </summary>
    public void Close() => _application?.Close(this);

    internal void Open(Application application, ulong id)
    {
        _application = application;
        Id = id;
    }

    internal void OnClosed()
    {
        _application = null;
        Closed?.Invoke(this, EventArgs.Empty);
    }
}