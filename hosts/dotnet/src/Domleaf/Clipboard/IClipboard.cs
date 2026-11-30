using Domleaf.Windowing;
namespace Domleaf.Clipboard;

/// <summary>
/// Plain text on the system clipboard associated with an open window. Calling from another thread or while the window is closed throws
/// <see cref="InvalidOperationException"/>. A pending operation is canceled when the window
/// closes or the event loop ends. Cancellation ends the wait with a typed reason.
/// </summary>
public interface IClipboard
{
    /// <summary>
    /// Reads plain text from the clipboard.
    /// </summary>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the text, an empty string for empty text, or null if no text format is available.</returns>
    /// <exception cref="DomleafException">The task faults if the platform cannot read the clipboard.</exception>
    Task<string?> GetTextAsync(CancellationToken cancellationToken = default);

    /// <summary>
    /// Replaces the clipboard contents with plain text.
    /// </summary>
    /// <param name="text">Plain text to place on the clipboard, including an empty string.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes when the clipboard accepts the text.</returns>
    /// <exception cref="ArgumentException">The text contains a null character.</exception>
    /// <exception cref="DomleafException">The task faults if the platform cannot write the clipboard.</exception>
    Task SetTextAsync(string text, CancellationToken cancellationToken = default);
}
