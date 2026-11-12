using System.Runtime.ExceptionServices;
using Domleaf.Interop;

namespace Domleaf;

/// <summary>
/// Runs work on the UI thread of the application while its message loop runs.
/// </summary>
public sealed class Dispatcher
{
    private readonly object _gate = new();
    private readonly Queue<Action> _pending = new();
    private readonly int _threadId = Environment.CurrentManagedThreadId;
    private NativeCore? _core;

    internal Dispatcher()
    {
        Context = new DispatcherContext(this);
    }

    internal SynchronizationContext Context { get; }

    /// <summary>
    /// Whether the calling thread is the UI thread.
    /// </summary>
    public bool CheckAccess() => Environment.CurrentManagedThreadId == _threadId;

    /// <summary>
    /// Queues an action for the UI thread; returns false once the message loop has ended.
    /// </summary>
    public bool Post(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);
        lock (_gate)
        {
            if (_core is null)
            {
                return false;
            }

            _pending.Enqueue(action);
            _core.Wake();
            return true;
        }
    }

    internal void Start(NativeCore core)
    {
        lock (_gate)
        {
            _core = core;
        }
    }

    internal void NotifyChanged(ulong target, string? property)
    {
        lock (_gate)
        {
            _core?.ModelChanged(target, property);
        }
    }

    internal void RunPending()
    {
        while (true)
        {
            Action? action;
            lock (_gate)
            {
                if (!_pending.TryDequeue(out action))
                {
                    return;
                }
            }

            action();
        }
    }

    /// <summary>
    /// Drops the queued work and releases the threads waiting for it.
    /// </summary>
    internal void Stop()
    {
        lock (_gate)
        {
            _core = null;
            _pending.Clear();
            Monitor.PulseAll(_gate);
        }
    }

    private void Send(SendOrPostCallback callback, object? state)
    {
        if (CheckAccess())
        {
            callback(state);
            return;
        }

        bool done = false;
        ExceptionDispatchInfo? failure = null;
        lock (_gate)
        {
            ObjectDisposedException.ThrowIf(_core is null, this);
            _pending.Enqueue(() =>
            {
                try
                {
                    callback(state);
                }
                catch (Exception exception)
                {
                    failure = ExceptionDispatchInfo.Capture(exception);
                }
                finally
                {
                    lock (_gate)
                    {
                        done = true;
                        Monitor.PulseAll(_gate);
                    }
                }
            });
            _core.Wake();
            while (!done && _core is not null)
            {
                Monitor.Wait(_gate);
            }

            ObjectDisposedException.ThrowIf(!done, this);
        }

        failure?.Throw();
    }

    private sealed class DispatcherContext(Dispatcher dispatcher) : SynchronizationContext
    {
        public override void Post(SendOrPostCallback d, object? state) => dispatcher.Post(() => d(state));

        public override void Send(SendOrPostCallback d, object? state) => dispatcher.Send(d, state);

        public override SynchronizationContext CreateCopy() => this;
    }
}