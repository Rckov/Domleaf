using Domleaf.Clipboard;
using Domleaf.Dialogs;
using Domleaf.Dom;
using Domleaf.Interop;
namespace Domleaf.Windowing;

/// <summary>
/// A UI-thread handle to a window. Native size and state are absent before opening.
/// Read-only snapshots remain available after closure.
/// </summary>
public sealed class Window
{
    internal Window(Application application, WindowOptions options)
    {
        OpenApplication = application;
        Page = options.Page;
        DataContext = options.DataContext;
        _title = options.Title;
        Owner = options.Owner;
    }
    private WindowClipboard? _clipboard;
    private WindowDialogs? _dialogs;

    /// <summary>
    /// Dialogs owned by this window.
    /// </summary>
    public IWindowDialogs Dialogs => _dialogs ??= new WindowDialogs(this);

    /// <summary>
    /// Access to the system's text clipboard on this window's UI thread.
    /// </summary>
    public IClipboard Clipboard => _clipboard ??= new WindowClipboard(this);

    internal Application OpenApplication
    {
        get;
    }


    internal NativeCore LiveCore(bool allowOpening = false)
    {
        var core = OpenApplication.GetActiveCore();
        if (!IsOpen && !(allowOpening && Lifecycle == WindowLifecycle.Opening))
        {
            throw new InvalidOperationException("The window is not open.");
        }

        return core;
    }

    /// <summary>
    /// Runs once after destruction of a window that successfully opened, including force shutdown.
    /// </summary>
    public event EventHandler? Closed;

    /// <summary>
    /// Resource address of the window's initial document.
    /// </summary>
    public string Page
    {
        get;
    }

    /// <summary>
    /// Root model used by bindings in the page.
    /// </summary>
    public object? DataContext
    {
        get;
    }

    /// <summary>
    /// Owning window, or null for an independent window.
    /// </summary>
    public Window? Owner
    {
        get;
    }

    private string _title;
    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string Title
    {
        get
        {
            OpenApplication.Dispatcher.VerifyAccess();
            return _title;
        }
        set
        {
            ArgumentNullException.ThrowIfNull(value);
            LiveCore(true).SetWindowTitle(Id, value);
            _title = value;
        }
    }

    /// <summary>
    /// Requests a new size in CSS pixels on the UI thread. ClientSize changes after OS confirmation.
    /// </summary>
    /// <param name="size">Requested client dimensions in CSS pixels.</param>
    public void Resize(Size size)
    {
        LiveCore(true).ResizeWindow(Id, size);
    }

    /// <summary>
    /// Requests a state transition on the UI thread. State tracks the OS-confirmed value.
    /// </summary>
    /// <param name="state">Requested presentation of the native window.</param>
    public void SetState(WindowState state)
    {
        LiveCore(true).SetWindowState(Id, state);
    }

    /// <summary>
    /// The creation and closure state observed on the UI thread.
    /// </summary>
    public WindowLifecycle Lifecycle { get { OpenApplication.Dispatcher.VerifyAccess(); return field; } private set; } = WindowLifecycle.Opening;

    /// <summary>
    /// Whether the native window is open, including while a close decision is pending.
    /// </summary>
    public bool IsOpen => Lifecycle is WindowLifecycle.Open or WindowLifecycle.ClosePending;

    /// <summary>
    /// Current client area in CSS pixels, or null before a native size is available.
    /// </summary>
    public Size? ClientSize
    {
        get
        {
            OpenApplication.Dispatcher.VerifyAccess();
            return field;
        }
        private set;
    }

    /// <summary>
    /// Observed native presentation, or null before the first snapshot.
    /// </summary>
    public WindowState? State
    {
        get
        {
            OpenApplication.Dispatcher.VerifyAccess();
            return field;
        }
        private set;
    }

    /// <summary>
    /// Raised when the client area changes size.
    /// </summary>
    public event EventHandler<SizeChangedEventArgs>? SizeChanged;

    /// <summary>
    /// Raised when the native presentation changes.
    /// </summary>
    public event EventHandler<StateChangedEventArgs>? StateChanged;

    /// <summary>
    /// Raised after the native window opens.
    /// </summary>
    public event EventHandler? Opened;

    internal void OnSnapshot(Size size, WindowState state)
    {
        var previousSize = ClientSize;
        var previousState = State;
        ClientSize = size;
        State = state;
        if (previousSize is { } oldSize && oldSize != size)
        {
            SizeChanged?.Invoke(this, new SizeChangedEventArgs(oldSize, size));
        }

        if (previousState is { } oldState && oldState != state)
        {
            StateChanged?.Invoke(this, new StateChangedEventArgs(oldState, state));
        }
    }

    private readonly TaskCompletionSource<bool> _opening = new(TaskCreationOptions.RunContinuationsAsynchronously);

    /// <summary>
    /// Waits for native opening. This method can be called from another thread.
    /// </summary>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes when the native window opens. Canceling the wait leaves the opening request in place.</returns>
    public Task WaitForOpenAsync(CancellationToken cancellationToken = default)
    {
        OpenApplication.VerifyWaitActive();
        return cancellationToken.CanBeCanceled ? WaitWithCancellation(cancellationToken) : _opening.Task;
    }

    private async Task WaitWithCancellation(CancellationToken token)
    {
        try
        {
            await _opening.Task.WaitAsync(token).ConfigureAwait(false);
        }
        catch (OperationCanceledException exception) when (exception is not DomleafOperationCanceledException && token.IsCancellationRequested)
        {
            throw new DomleafOperationCanceledException(CancellationReason.Requested, token);
        }
    }

    internal void OnOpened()
    {
        Lifecycle = WindowLifecycle.Open;
        _opening.TrySetResult(true);
        Opened?.Invoke(this, EventArgs.Empty);
    }

    internal void OnFailed(string detail)
    {
        Lifecycle = WindowLifecycle.Failed;
        _opening.TrySetException(new DomleafException(DomleafErrorCode.PlatformFailure, detail));
    }

    /// <summary>
    /// Identifier assigned to the window by its application.
    /// </summary>
    public ulong Id
    {
        get
        {
            OpenApplication.Dispatcher.VerifyAccess();
            return field;
        }
        internal set;
    }

    /// <summary>
    /// Requests closure on the UI thread. Concurrent requests share the decision. Forced shutdown cancels pending requests.
    /// </summary>
    /// <returns>Completes with true if closing commits, or false if an affected window vetoes it.</returns>
    public Task<bool> RequestCloseAsync()
    {
        var core = OpenApplication.GetActiveCore();
        if (Lifecycle is WindowLifecycle.Closed or WindowLifecycle.Failed)
        {
            return Task.FromResult(true);
        }

        var task = core.RequestClose(Id);
        if (Lifecycle == WindowLifecycle.Opening)
        {
            OnClosed(CancellationReason.Requested);
        }

        return task;
    }

    /// <summary>
    /// Raised on the UI thread to collect the window's close decision.
    /// </summary>
    public event EventHandler<ClosingEventArgs>? Closing;
    private ClosingEventArgs? _decision;
    internal void OnClosePending()
    {
        Lifecycle = WindowLifecycle.ClosePending;
    }

    internal void OnVetoed()
    {
        Lifecycle = WindowLifecycle.Open;
    }

    internal void OnClosing(ulong ticket)
    {
        var args = new ClosingEventArgs(OpenApplication.Dispatcher, allow =>
        {
            if (!OpenApplication.Stopping)
            {
                OpenApplication.GetActiveCore().Vote(Id, ticket, allow);
            }
        });
        _decision = args;
        try
        {
            Closing?.Invoke(this, args);
        }
        catch
        {
            args.Stop();
            throw;
        }
        args.EndDispatch();
    }

    /// <summary>
    /// Runs synchronous DOM work on the UI thread. The document and its nodes
    /// expire when the callback returns. Closing the owner cancels work still pending.
    /// </summary>
    /// <param name="update">Work to perform while the document is available.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes when the callback finishes. A callback exception faults the task.</returns>
    public Task UpdateDomAsync(Action<Document> update, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(update);
        return UpdateDomAsync(document => { update(document); return true; }, cancellationToken);
    }

    /// <summary>
    /// Runs a function on the UI thread with access to the window's document. Copy any data needed after the callback returns.
    /// </summary>
    /// <typeparam name="T">Type of the callback result.</typeparam>
    /// <param name="update">Work to perform while the document is available.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the callback's result, or faults if the callback throws.</returns>
    public Task<T> UpdateDomAsync<T>(Func<Document, T> update, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(update);
        if (typeof(Task).IsAssignableFrom(typeof(T)) || typeof(T) == typeof(ValueTask)
            || (typeof(T).IsGenericType && typeof(T).GetGenericTypeDefinition() == typeof(ValueTask<>)))
        {
            throw new ArgumentException("DOM callbacks must finish synchronously.", nameof(update));
        }

        return LiveCore(true).UpdateDomAsync(Id, update, cancellationToken);
    }

    internal void OnClosed(CancellationReason reason = CancellationReason.ApplicationStopping)
    {
        _decision?.Stop();
        bool opened = IsOpen;
        Lifecycle = WindowLifecycle.Closed;
        if (opened)
        {
            Closed?.Invoke(this, EventArgs.Empty);
        }
        else
        {
            _opening.TrySetFromTask(DomleafOperationCanceledException.CanceledTask<bool>(
            new DomleafOperationCanceledException(reason, new CancellationToken(true))));
        }
    }
}