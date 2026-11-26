namespace Domleaf;

/// <summary>Plain text on the system clipboard associated with an open window.</summary>
/// <remarks>Calling from another thread or while the window is closed throws
/// <see cref="InvalidOperationException"/>. A pending operation is canceled when the window
/// closes or the event loop ends. Clipboard access requires a native Domleaf engine with the
/// text clipboard exports. Older engines throw <see cref="NotSupportedException"/>.</remarks>
public interface IClipboard
{
    /// <summary>Returns the text, or null when the clipboard does not offer plain text.</summary>
    /// <exception cref="DomleafException">The platform could not read the clipboard.</exception>
    Task<string?> GetTextAsync();

    /// <summary>Replaces the clipboard contents with plain text, completing when the platform accepts it.</summary>
    /// <exception cref="ArgumentException">The text contains a null character.</exception>
    /// <exception cref="DomleafException">The platform could not write the clipboard.</exception>
    Task SetTextAsync(string text);
}