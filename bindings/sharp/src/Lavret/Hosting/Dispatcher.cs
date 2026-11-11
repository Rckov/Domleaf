using System.Runtime.ExceptionServices;
using Lavret.Interop;

namespace Lavret.Hosting;

/// <summary>
/// Runs work on the thread that owns the application, from any thread.
/// </summary>
public sealed class Dispatcher
{
    private readonly Lock _gate = new();
    private readonly Queue<Action> _pending = new();
    private readonly int _threadId = Environment.CurrentManagedThreadId;
    private NativeCore? _core;

    internal Dispatcher()
    {
        Context = new DispatcherContext(this);
    }

    /// <summary>
    /// The synchronization context that brings <c>await</c> continuations back to the owning thread.
    /// </summary>
    internal SynchronizationContext Context { get; }

    /// <summary>
    /// Whether the calling thread owns the application.
    /// </summary>
    public bool CheckAccess() => Environment.CurrentManagedThreadId == _threadId;

    /// <summary>
    /// Queues an action for the owning thread; returns false once the application is disposed.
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

    /// <summary>
    /// Forwards a model change unless the application is already disposed.
    /// </summary>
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
    /// Stops accepting work before the engine is freed; queued actions are dropped.
    /// </summary>
    internal void Shutdown()
    {
        lock (_gate)
        {
            _core = null;
            _pending.Clear();
        }
    }

    private sealed class DispatcherContext(Dispatcher dispatcher) : SynchronizationContext
    {
        public override void Post(SendOrPostCallback d, object? state) => dispatcher.Post(() => d(state));

        public override void Send(SendOrPostCallback d, object? state)
        {
            if (dispatcher.CheckAccess())
            {
                d(state);
                return;
            }

            using ManualResetEventSlim done = new();
            ExceptionDispatchInfo? failure = null;
            bool posted = dispatcher.Post(() =>
            {
                try
                {
                    d(state);
                }
                catch (Exception exception)
                {
                    failure = ExceptionDispatchInfo.Capture(exception);
                }
                finally
                {
                    done.Set();
                }
            });
            ObjectDisposedException.ThrowIf(!posted, dispatcher);
            done.Wait();
            failure?.Throw();
        }

        public override SynchronizationContext CreateCopy() => this;
    }
}