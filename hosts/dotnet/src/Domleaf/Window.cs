namespace Domleaf;

/// <summary>
/// A window that shows a page bound to a model.
/// </summary>
/// <param name="page">The path of the page in the resource provider, such as <c>Views/Main.html</c>.</param>
/// <exception cref="ArgumentNullException">The page is null.</exception>
public sealed class Window(string page)
{
    private Application? _application;
    private WindowClipboard? _clipboard;

    /// <summary>Access to the system's text clipboard on this window's UI thread.</summary>
    public IClipboard Clipboard => _clipboard ??= new WindowClipboard(this);

    internal Application OpenApplication => _application ?? throw new InvalidOperationException("The window is not open.");

    internal void CompleteClipboard(ulong request, DomleafErrorCode status, string? text) => _clipboard?.Complete(request, status, text);

    /// <summary>
    /// Raised after the window closed.
    /// </summary>
    public event EventHandler? Closed;

    public string Page { get; } = page ?? throw new ArgumentNullException(nameof(page));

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
    /// Requests closure on the application's UI thread; does nothing if the window is not open.
    /// </summary>
    /// <exception cref="InvalidOperationException">The window is open and the call is not on its UI thread.</exception>
    public void Close() => _application?.Close(this);

    /// <summary>
    /// Queues DOM work on the UI thread, even when called inside a handler. The callback is dropped
    /// if the window closes first. Its document and nodes expire when the callback returns.
    /// </summary>
    /// <exception cref="InvalidOperationException">The window is not open, the call is not on the UI thread or the loop has ended.</exception>
    public void UpdateDom(Action<Document> update)
    {
        ArgumentNullException.ThrowIfNull(update);
        OpenApplication.UpdateDom(this, update);
    }

    internal void Open(Application application, ulong id)
    {
        _application = application;
        Id = id;
    }

    internal void OnClosed()
    {
        _application = null;
        _clipboard?.Close();
        Closed?.Invoke(this, EventArgs.Empty);
    }
}