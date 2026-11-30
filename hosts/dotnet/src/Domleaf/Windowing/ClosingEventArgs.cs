using Domleaf.Threading;

namespace Domleaf.Windowing;

/// <summary>A single window's decision in a close attempt. Cancel is cumulative.
/// A deferral keeps the decision open after the event handler returns.</summary>
public sealed class ClosingEventArgs : EventArgs
{
    private readonly Dispatcher _dispatcher;
    private Action<bool>? _vote;
    private int _remaining;
    private bool _dispatching = true;
    private bool _cancel;

    internal ClosingEventArgs(Dispatcher dispatcher, Action<bool> vote)
    {
        _dispatcher = dispatcher;
        _vote = vote;
    }

    public bool Cancel
    {
        get { _dispatcher.VerifyAccess(); return _cancel; }
        set
        {
            _dispatcher.VerifyAccess();
            if (_vote is null) throw new InvalidOperationException("The closing decision has ended.");
            _cancel |= value;
        }
    }

    /// <summary>Acquire on the UI thread during the synchronous event. Complete on any thread.</summary>
    public CloseDeferral GetDeferral()
    {
        _dispatcher.VerifyAccess();
        if (!_dispatching || _vote is null) throw new InvalidOperationException("The closing event has returned.");
        _remaining++;
        return new CloseDeferral(this);
    }

    internal void EndDispatch()
    {
        _dispatching = false;
        FinishIfReady();
    }

    internal void Stop() => _vote = null;

    internal void Complete()
    {
        if (!_dispatcher.CheckAccess()) { _dispatcher.Post(Complete); return; }
        if (_vote is null) return;
        _remaining--;
        FinishIfReady();
    }

    private void FinishIfReady()
    {
        if (_dispatching || _remaining != 0) return;
        var vote = _vote;
        _vote = null;
        vote?.Invoke(!_cancel);
    }
}

/// <summary>Completes a deferred close decision once. Dispose and Complete are safe on any thread.</summary>
public sealed class CloseDeferral : IDisposable
{
    private ClosingEventArgs? _decision;
    internal CloseDeferral(ClosingEventArgs decision) => _decision = decision;
    public void Complete() => Interlocked.Exchange(ref _decision, null)?.Complete();
    public void Dispose() => Complete();
}
