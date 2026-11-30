using Domleaf.Interop;

namespace Domleaf;

/// <summary>Runs work on the application's UI thread.</summary>
public sealed class Dispatcher
{
    private readonly object _gate = new();
    private readonly Queue<Action> _pending = new();
    private readonly int _threadId = Environment.CurrentManagedThreadId;
    private readonly HashSet<Action> _active = [];
    private NativeCore? _core;

    internal Dispatcher() => Context = new DispatcherContext(this);

    internal SynchronizationContext Context { get; }
    public bool CheckAccess() => Environment.CurrentManagedThreadId == _threadId;

    /// <exception cref="InvalidOperationException">The calling thread is not the UI thread.</exception>
    public void VerifyAccess()
    {
        if (!CheckAccess())
        {
            throw new InvalidOperationException("The call must come from the UI thread.");
        }
    }

    /// <summary>Queues work from any thread. Returns false after shutdown starts.
    /// Accepted work still in the queue can be discarded at shutdown.</summary>
    public bool Post(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);
        lock (_gate)
        {
            if (_core is null || !_core.TryWake()) return false;
            _pending.Enqueue(action);
            return true;
        }
    }

    /// <summary>Queues the action on the UI thread. Cancellation or shutdown cancels the returned task.</summary>
    public Task InvokeAsync(Action action, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(action);
        return InvokeAsync(() => { action(); return true; }, cancellationToken);
    }

    /// <summary>Queues the callback on the UI thread. Its result or exception completes the task.
    /// Cancellation does not interrupt user code that has started.</summary>
    public Task<T> InvokeAsync<T>(Func<T> callback, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(callback);
        return Submit(() => Task.FromResult(callback()), cancellationToken);
    }

    /// <summary>Starts the callback on the UI thread. Shutdown or cancellation ends the public wait
    /// even if the callback's task still has work outstanding.</summary>
    public Task InvokeAsync(Func<Task> callback, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(callback);
        return Submit(async () => { await callback().ConfigureAwait(false); return true; }, cancellationToken);
    }

    /// <summary>Starts the callback on the UI thread and observes its eventual result.
    /// Shutdown or cancellation can finish the public task before the callback returns.</summary>
    public Task<T> InvokeAsync<T>(Func<Task<T>> callback, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(callback);
        return Submit(callback, cancellationToken);
    }

    private Task<T> Submit<T>(Func<Task<T>> callback, CancellationToken token)
    {
        lock (_gate)
        {
            if (_core is null) throw new InvalidOperationException("The dispatcher has stopped.");
            if (token.IsCancellationRequested)
                return DomleafOperationCanceledException.CanceledTask<T>(
                    new DomleafOperationCanceledException(CancellationReason.Requested, token));

            TaskCompletionSource<T> completion = new(TaskCreationOptions.RunContinuationsAsynchronously);
            var requested = token.Register(() => Cancel(CancellationReason.Requested, token));
            Action stop = () => Cancel(CancellationReason.ApplicationStopping, new CancellationToken(true));
            _active.Add(stop);
            _ = ReleaseRegistrationsAsync(completion.Task, requested, stop);
            try
            {
                var delivery = _core.DispatchAsync(() =>
                {
                    if (!completion.Task.IsCompleted) _ = RunAsync();
                }, token);
                _ = ObserveDeliveryAsync(delivery);
            }
            catch (Exception error)
            {
                completion.TrySetException(error);
                throw;
            }
            return completion.Task;

            async Task ObserveDeliveryAsync(Task delivery)
            {
                try { await delivery.ConfigureAwait(false); }
                catch (OperationCanceledException error)
                {
                    completion.TrySetFromTask(DomleafOperationCanceledException.CanceledTask<T>(error));
                }
                catch (Exception error) { completion.TrySetException(error); }
            }

            void Cancel(CancellationReason reason, CancellationToken cancellationToken) =>
                completion.TrySetFromTask(DomleafOperationCanceledException.CanceledTask<T>(
                    new DomleafOperationCanceledException(reason, cancellationToken)));

            async Task RunAsync()
            {
                try { completion.TrySetResult(await callback().ConfigureAwait(false)); }
                catch (OperationCanceledException error)
                {
                    completion.TrySetFromTask(DomleafOperationCanceledException.CanceledTask<T>(error));
                }
                catch (Exception error) { completion.TrySetException(error); }
            }
        }
    }

    private async Task ReleaseRegistrationsAsync(Task task, CancellationTokenRegistration requested, Action stop)
    {
        await task.ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
        requested.Unregister();
        lock (_gate) _active.Remove(stop);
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
        Action? run;
        lock (_gate)
        {
            _pending.TryDequeue(out run);
        }

        run?.Invoke();
    }

    internal void Stop()
    {
        lock (_gate)
        {
            _core = null;
            _pending.Clear();
            foreach (Action stop in _active) stop();
            _active.Clear();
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
            }
            else
            {
                dispatcher.InvokeAsync(() => d(state)).GetAwaiter().GetResult();
            }
        }

        public override SynchronizationContext CreateCopy() => this;
    }
}