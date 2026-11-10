using System.Collections.Concurrent;
using Lavret.Binding;

namespace Lavret.Platforms.Windows;

internal sealed class WindowDispatcher(nint window, int threadId) : IUiDispatcher
{
    private readonly ConcurrentQueue<Action> _pending = new();

    public bool CheckAccess() => Environment.CurrentManagedThreadId == threadId;

    public void Post(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);
        _pending.Enqueue(action);
        WindowsNative.PostMessage(window, WindowsWindow.DispatchMessage, 0, 0);
    }

    public void RunPending()
    {
        while (_pending.TryDequeue(out Action? action))
        {
            action();
        }
    }
}