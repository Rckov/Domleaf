namespace Domleaf.Windowing;

/// <summary>
/// Who draws the frame and title bar of a window.
/// </summary>
public enum WindowChrome
{
    /// <summary>
    /// The system draws them.
    /// </summary>
    Native,

    /// <summary>
    /// The page draws them with <c>data-window-drag</c> and <c>data-window-action</c> elements.
    /// </summary>
    Custom,
}