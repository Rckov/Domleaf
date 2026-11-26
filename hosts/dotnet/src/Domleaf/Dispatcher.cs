using Domleaf.Interop;

namespace Domleaf;

/// <summary>Runs work on the application's UI thread.</summary>
public sealed class Dispatcher
{
    private readonly object _gate = new();
    private readonly Queue<(Action Run, Action? Abandon)> _pending = new();
    private readonly int _threadId = Environment.CurrentManagedThreadId;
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

    /// <summary>Queues an action. Returns false after shutdown. Exceptions from the action propagate to Application.Run.</summary>
    public bool Post(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);
        return Enqueue(action, null);
    }

    /// <summary>Queues work, including calls made on the UI thread. Await the task for completion or failure.</summary>
    /// <exception cref="ObjectDisposedException">The dispatcher stops before the callback runs.</exception>
    public Task InvokeAsync(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);
        return InvokeAsync(() =>
        {
            action();
            return true;
        });
    }

    /// <summary>Queues a function and returns its result. The task faults if the dispatcher stops before execution.</summary>
    public Task<T> InvokeAsync<T>(Func<T> callback)
    {
        ArgumentNullException.ThrowIfNull(callback);
        TaskCompletionSource<T> completion = new(TaskCreationOptions.RunContinuationsAsynchronously);
        if (!Enqueue(Run, Abandon))
        {
            Abandon();
        }

        return completion.Task;

        void Run()
        {
            try
            {
                completion.SetResult(callback());
            }
            catch (OperationCanceledException error)
            {
                completion.SetCanceled(error.CancellationToken);
            }
            catch (Exception error)
            {
                completion.SetException(error);
            }
        }

        void Abandon() => completion.SetException(new ObjectDisposedException(nameof(Dispatcher)));
    }

    /// <summary>Starts an asynchronous callback on the UI thread and awaits its returned task.
    /// Finish UI-bound continuations before ending the message loop.</summary>
    public Task InvokeAsync(Func<Task> callback) => InvokeAsync<Task>(callback).Unwrap();

    /// <summary>Starts an asynchronous callback on the UI thread and returns its eventual result.
    /// Finish UI-bound continuations before ending the message loop.</summary>
    public Task<T> InvokeAsync<T>(Func<Task<T>> callback) => InvokeAsync<Task<T>>(callback).Unwrap();

    private bool Enqueue(Action run, Action? abandon)
    {
        lock (_gate)
        {
            if (_core is null)
            {
                return false;
            }

            _core.Wake();
            _pending.Enqueue((run, abandon));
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
        Action? run;
        lock (_gate)
        {
            run = _pending.TryDequeue(out var item) ? item.Run : null;
        }

        run?.Invoke();
    }

    internal void Stop()
    {
        lock (_gate)
        {
            _core = null;
            while (_pending.TryDequeue(out var item))
            {
                item.Abandon?.Invoke();
            }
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