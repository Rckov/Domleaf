using Lavret.Hosting;

namespace Lavret.Windowing;

/// <summary>
/// A window opened by <see cref="Application.OpenWindow"/>.
/// </summary>
public sealed class Window
{
    private readonly Application _application;

    internal Window(Application application, ulong id, ulong document)
    {
        _application = application;
        Id = id;
        Document = document;
    }

    /// <summary>
    /// Raised after the window closed and its page was released.
    /// </summary>
    public event EventHandler? Closed;

    public bool IsOpen { get; private set; } = true;

    internal ulong Id { get; }

    internal ulong Document { get; }

    /// <summary>
    /// Closes the window; does nothing when it is already closed.
    /// </summary>
    public void Close()
    {
        if (IsOpen)
        {
            _application.CloseWindow(this);
        }
    }

    internal void OnClosed()
    {
        IsOpen = false;
        Closed?.Invoke(this, EventArgs.Empty);
    }
}