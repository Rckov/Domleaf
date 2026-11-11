using Lavret.Hosting;

namespace Lavret.Windowing;

/// <summary>
/// A window opened by <see cref="Application.OpenWindow"/>.
/// </summary>
public sealed class Window
{
    private readonly Application _application;

    internal Window(Application application, ulong id)
    {
        _application = application;
        Id = id;
    }

    /// <summary>
    /// Raised after the window closed.
    /// </summary>
    public event EventHandler? Closed;

    public bool IsOpen { get; private set; } = true;

    internal ulong Id { get; }

    /// <summary>
    /// Asks the window to close; does nothing when it is already closed.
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