using Domleaf.Threading;

namespace Domleaf.Windowing;

/// <summary>
/// A window's pending close decision.
/// A deferral keeps the decision open after the event handler returns.
/// </summary>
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

    /// <summary>
    /// Set to true on the UI thread to veto this close attempt. A later assignment of false preserves the veto.
    /// </summary>
    /// <exception cref="InvalidOperationException">The caller is on another thread, or the decision has ended and the caller sets the property.</exception>
    public bool Cancel
    {
        get
        {
            _dispatcher.VerifyAccess();
            return _cancel;
        }
        set
        {
            _dispatcher.VerifyAccess();
            if (_vote is null)
            {
                throw new InvalidOperationException("The closing decision has ended.");
            }

            _cancel |= value;
        }
    }

    /// <summary>
    /// Acquire on the UI thread during the synchronous event. Complete on any thread.
    /// </summary>
    /// <returns>A deferral that holds the decision open until completed or disposed.</returns>
    /// <exception cref="InvalidOperationException">The caller is on another thread or the closing event has returned.</exception>
    public CloseDeferral GetDeferral()
    {
        _dispatcher.VerifyAccess();
        if (!_dispatching || _vote is null)
        {
            throw new InvalidOperationException("The closing event has returned.");
        }

        _remaining++;
        return new CloseDeferral(this);
    }

    internal void EndDispatch()
    {
        _dispatching = false;
        FinishIfReady();
    }

    internal void Stop()
    {
        _vote = null;
    }

    internal void Complete()
    {
        if (!_dispatcher.CheckAccess())
        {
            _dispatcher.Post(Complete);
            return;
        }
        if (_vote is null)
        {
            return;
        }

        _remaining--;
        FinishIfReady();
    }

    private void FinishIfReady()
    {
        if (_dispatching || _remaining != 0)
        {
            return;
        }

        var vote = _vote;
        _vote = null;
        vote?.Invoke(!_cancel);
    }
}

/// <summary>
/// Completes a deferred close decision once. Dispose and Complete are safe on any thread.
/// </summary>
public sealed class CloseDeferral : IDisposable
{
    private ClosingEventArgs? _decision;
    internal CloseDeferral(ClosingEventArgs decision) => _decision = decision;
    /// <summary>
    /// Releases this deferral. Repeated calls have no further effect.
    /// </summary>
    public void Complete()
    {
        Interlocked.Exchange(ref _decision, null)?.Complete();
    }

    /// <summary>
    /// Releases this deferral, as Complete does.
    /// </summary>
    public void Dispose()
    {
        Complete();
    }
}
