using Domleaf.Interop;

namespace Domleaf;

internal sealed class WindowClipboard(Window window) : IClipboard
{
    private readonly Dictionary<ulong, TaskCompletionSource<string?>> _pending = [];
    private ulong _lastRequest;

    public Task<string?> GetTextAsync() => Request(null);

    public Task SetTextAsync(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        if (text.Contains('\0'))
        {
            throw new ArgumentException("Clipboard text contains a null character.", nameof(text));
        }

        return Request(text);
    }

    private Task<string?> Request(string? text)
    {
        NativeCore core = window.OpenApplication.GetClipboardCore();
        ulong request = checked(++_lastRequest);
        TaskCompletionSource<string?> completion = new(TaskCreationOptions.RunContinuationsAsynchronously);
        _pending.Add(request, completion);
        try
        {
            core.RequestClipboard(window.Id, request, text);
        }
        catch
        {
            _pending.Remove(request);
            throw;
        }

        return completion.Task;
    }

    internal void Complete(ulong request, DomleafErrorCode status, string? text)
    {
        if (_pending.Remove(request, out var completion))
        {
            if (status == 0)
            {
                completion.SetResult(text);
            }
            else
            {
                completion.SetException(new DomleafException(status, text ?? "Clipboard operation failed."));
            }
        }
    }

    internal void Close()
    {
        foreach (var completion in _pending.Values)
        {
            completion.SetCanceled();
        }

        _pending.Clear();
    }
}