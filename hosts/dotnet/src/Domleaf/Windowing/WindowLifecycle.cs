namespace Domleaf.Windowing;

/// <summary>
/// Lifecycle of a window handle on its application thread.
/// </summary>
public enum WindowLifecycle
{
    /// <summary>
    /// The application accepted the request to create the window.
    /// </summary>
    Opening,

    /// <summary>
    /// The native window has opened.
    /// </summary>
    Open,

    /// <summary>
    /// A close decision is outstanding.
    /// </summary>
    ClosePending,

    /// <summary>
    /// The window is closed or its creation was canceled.
    /// </summary>
    Closed,

    /// <summary>
    /// The native window could not open.
    /// </summary>
    Failed
}
