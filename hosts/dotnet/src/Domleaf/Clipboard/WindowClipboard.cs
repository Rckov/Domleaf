using Domleaf.Windowing;

namespace Domleaf.Clipboard;

internal sealed class WindowClipboard(Window window) : IClipboard
{
    public Task<string?> GetTextAsync(CancellationToken cancellationToken = default)
    {
        return window.LiveCore().ReadClipboardAsync(window.Id, cancellationToken);
    }

    public Task SetTextAsync(string text, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(text);
        if (text.Contains('\0'))
        {
            throw new ArgumentException("Clipboard text contains a null character.", nameof(text));
        }

        return window.LiveCore().WriteClipboardAsync(window.Id, text, cancellationToken);
    }
}
