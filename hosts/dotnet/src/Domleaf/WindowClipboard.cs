using Domleaf.Interop;

namespace Domleaf;

internal sealed class WindowClipboard(Window window) : IClipboard
{
    public Task<string?> GetTextAsync(CancellationToken cancellationToken = default) =>
        window.OpenApplication.GetClipboardCore().ReadClipboardAsync(window.Id, cancellationToken);

    public Task SetTextAsync(string text, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(text);
        if (text.Contains('\0')) throw new ArgumentException("Clipboard text contains a null character.", nameof(text));
        return window.OpenApplication.GetClipboardCore().WriteClipboardAsync(window.Id, text, cancellationToken);
    }
}