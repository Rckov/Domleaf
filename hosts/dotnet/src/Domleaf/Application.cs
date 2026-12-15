using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Domleaf.Binding;
using Domleaf.Interop;
using Domleaf.Resources;
using Domleaf.Threading;
using Domleaf.Windowing;

namespace Domleaf;

/// <summary>
/// The user interface of a process: its windows and its message loop.
/// </summary>
public sealed class Application : IDisposable
{
    private readonly Dictionary<string, Func<object?, object?>> _converters = [with(StringComparer.Ordinal)];
    private readonly Dictionary<string, Func<ComponentContext, object>> _components = [with(StringComparer.OrdinalIgnoreCase)];
    private readonly Dictionary<ulong, Window> _windows = [];
    private readonly HostCallbacks _callbacks;
    private readonly GCHandle _handle;
    private readonly NativeCore _core;
    private ExceptionDispatchInfo? _failure;
    private bool _runCalled;
    private bool _running;
    private bool _disposing;
    private volatile bool _ended;
    private volatile bool _stopping;
    private volatile bool _disposed;

    /// <summary>
    /// Creates an application on the main UI thread (STA on Windows), reading embedded resources from the entry assembly.
    /// Resource names must match their paths, such as <c>Views/Main.html</c>.
    /// </summary>
    /// <exception cref="InvalidOperationException">The Windows thread is not STA, or there is no managed entry assembly. An unmanaged host must supply an <see cref="IResourceProvider"/>.</exception>
    /// <exception cref="DomleafException">The process already created an application.</exception>
    public Application()
        : this(new EmbeddedResourceProvider(Assembly.GetEntryAssembly()
            ?? throw new InvalidOperationException("There is no managed entry assembly. Supply an IResourceProvider explicitly.")))
    {
    }

    /// <summary>
    /// Creates the application on the calling thread, which becomes its UI thread.
    /// </summary>
    /// <param name="resources">Provider for the application's pages and assets.</param>
    /// <exception cref="InvalidOperationException">The calling Windows thread is not in a single-threaded apartment.</exception>
    /// <exception cref="DomleafException">The process already created an application.</exception>
    public Application(IResourceProvider resources)
    {
        ArgumentNullException.ThrowIfNull(resources);
        if (OperatingSystem.IsWindows() && Thread.CurrentThread.GetApartmentState() != ApartmentState.STA)
        {
            throw new InvalidOperationException(
                "The application needs a single-threaded apartment; mark Main with [STAThread].");
        }

        Resources = resources;
        Desktop = new global::Domleaf.Desktop.DesktopIntegration(this);
        PlatformPreferences = new(this);
        Dispatcher = new Dispatcher();
        Objects = new ObjectRegistry(Dispatcher);
        _callbacks = new HostCallbacks(this);
        _handle = GCHandle.Alloc(_callbacks);
        try
        {
            _core = new NativeCore(HostCallbacks.CreateTable(GCHandle.ToIntPtr(_handle)));
        }
        catch
        {
            _handle.Free();
            _callbacks.Dispose();
            throw;
        }

        Dispatcher.Start(_core);
    }

    /// <summary>
    /// Raised on the UI thread for a binding that failed or a file that did not load.
    /// </summary>
    public event EventHandler<Diagnostics.DomleafDiagnostic>? DiagnosticReported;

    /// <summary>
    /// Schedules work on the application thread.
    /// </summary>
    public Dispatcher Dispatcher
    {
        get;
    }

    /// <summary>
    /// Access to the platform's URI and storage-item handlers.
    /// </summary>
    public global::Domleaf.Desktop.IDesktopIntegration Desktop
    {
        get;
    }
    internal global::Domleaf.Desktop.PlatformPreferences PlatformPreferences
    {
        get;
    }

    /// <summary>
    /// Current platform preferences and change notifications.
    /// </summary>
    public global::Domleaf.Desktop.IPlatformPreferences Preferences => PlatformPreferences;
    internal void WatchPreferences(bool watch)
    {
        GetActiveCore().WatchPreferences(GCHandle.ToIntPtr(_handle), watch);
    }

    /// <summary>
    /// Queries currently available services on the UI thread. Cancellation or application
    /// shutdown ends the wait with a canceled task. The snapshot describes this engine only.
    /// </summary>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with availability at the time of the query.</returns>
    public Task<Desktop.PlatformCapabilities> GetCapabilitiesAsync(CancellationToken cancellationToken = default)
    {
        VerifyActive();
        return _core.GetCapabilitiesAsync(cancellationToken);
    }

    internal IResourceProvider Resources
    {
        get;
    }

    internal ObjectRegistry Objects
    {
        get;
    }

    /// <summary>
    /// Registers a converter that pages apply with <c>{Value | name}</c>; a name registers once. Call on the UI thread before the message loop ends.
    /// </summary>
    /// <param name="name">Converter name used in markup.</param>
    /// <param name="converter">Function that converts the bound value.</param>
    /// <exception cref="ArgumentException">A converter with the name is already registered.</exception>
    public void AddConverter(string name, Func<object?, object?> converter)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentNullException.ThrowIfNull(converter);
        VerifyActive();
        _converters.Add(name, converter);
    }

    /// <summary>
    /// Registers a model factory for a component tag. Register each tag once on the UI thread
    /// before the message loop ends. Tag matching ignores case.
    /// </summary>
    /// <param name="tag">Component tag used in markup.</param>
    /// <param name="factory">Creates a model for the component instance.</param>
    /// <exception cref="ArgumentException">A component with the tag is already registered.</exception>
    public void AddComponent(string tag, Func<ComponentContext, object> factory)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(tag);
        ArgumentNullException.ThrowIfNull(factory);
        VerifyActive();
        _components.Add(tag, factory);
    }

    /// <summary>
    /// Queues creation on the UI thread. WaitForOpenAsync observes native creation
    /// and reports resource or platform errors after submission.
    /// </summary>
    /// <param name="options">Settings for this request.</param>
    /// <returns>A handle to the pending window. Wait for opening before using its native state.</returns>
    public Window OpenWindow(WindowOptions options)
    {
        VerifyActive();
        ArgumentNullException.ThrowIfNull(options);
        ArgumentException.ThrowIfNullOrWhiteSpace(options.Page);
        ArgumentNullException.ThrowIfNull(options.Title);
        if (!Enum.IsDefined(options.InitialState) || !Enum.IsDefined(options.Chrome))
        {
            throw new ArgumentOutOfRangeException(nameof(options));
        }

        if (options.Owner is { } owner)
        {
            if (owner.OpenApplication != this)
            {
                throw new ArgumentException("The owner belongs to another application.", nameof(options));
            }

            if (owner.Lifecycle != WindowLifecycle.Open)
            {
                throw new InvalidOperationException("The owner must be open.");
            }
        }

        Window window = new(this, options);
        string path = window.Page.Replace('\\', '/').TrimStart('/');
        _windows.EnsureCapacity(checked(_windows.Count + 1));
        ulong root = window.DataContext is null ? 0 : Objects.Add(window.DataContext);
        ulong id;
        try
        {
            id = _core.OpenWindow(ResourceAddress.For(path), root, options);
        }
        catch
        {
            if (root != 0)
            {
                Objects.Release(root);
            }

            throw;
        }

        window.Id = id;
        _windows.Add(id, window);
        return window;
    }

    /// <summary>
    /// Runs until no windows or queued requests remain, Quit is requested, or a failure ends the loop, then closes the windows still open.
    /// </summary>
    /// <exception cref="InvalidOperationException">The caller is on another thread or the application has already entered its message loop.</exception>
    /// <exception cref="Exception">The first exception thrown by a command, posted work or an event handler.</exception>
    public void Run()
    {
        ObjectDisposedException.ThrowIf(_disposed || _disposing, this);
        Dispatcher.VerifyAccess();
        if (_runCalled)
        {
            throw new InvalidOperationException("The message loop can run once.");
        }

        _runCalled = true;
        _running = true;
        SynchronizationContext? previous = SynchronizationContext.Current;
        SynchronizationContext.SetSynchronizationContext(Dispatcher.Context);
        try
        {
            _core.Run();
        }
        catch (Exception exception)
        {
            _failure ??= ExceptionDispatchInfo.Capture(exception);
        }
        finally
        {
            _running = false;
            SynchronizationContext.SetSynchronizationContext(previous);
            ExceptionDispatchInfo? closeFailure = End();
            _failure ??= closeFailure;
        }

        ExceptionDispatchInfo? failure = _failure;
        _failure = null;
        failure?.Throw();
    }

    /// <summary>
    /// Requests that the message loop end, closing all windows. Call on the UI thread before the loop ends;
    /// from another thread, use <see cref="Dispatcher.Post"/>. This does not interrupt the current callback or dispose the application.
    /// </summary>
    /// <exception cref="InvalidOperationException">The call is not on the UI thread or the message loop has ended.</exception>
    /// <exception cref="ObjectDisposedException">The application has been disposed.</exception>
    public void Quit()
    {
        VerifyActive();
        _stopping = true;
        Dispatcher.Stop();
        _core.Quit();
        if (!_running)
        {
            End()?.Throw();
        }
    }

    /// <summary>
    /// Ends the message loop if it has not ended and releases the engine; call it on the UI thread.
    /// </summary>
    /// <exception cref="InvalidOperationException">The caller is on another thread or the message loop is active.</exception>
    public void Dispose()
    {
        if (_disposed || _disposing)
        {
            return;
        }

        Dispatcher.VerifyAccess();
        VerifyNotRunning();
        _disposing = true;
        try
        {
            ExceptionDispatchInfo? failure = End();
            _core.Dispose();
            _disposed = true;
            _handle.Free();
            _callbacks.Dispose();
            (failure ?? _failure)?.Throw();
        }
        finally
        {
            _disposing = false;
        }
    }

    internal NativeCore GetActiveCore()
    {
        VerifyActive();
        return _core;
    }



    /// <summary>
    /// Requests graceful exit on the UI thread. A veto returns false. Forced shutdown cancels the task.
    /// </summary>
    /// <returns>Completes with true if the exit commits, or false if a window vetoes it.</returns>
    public Task<bool> RequestExitAsync()
    {
        return GetActiveCore().RequestExit();
    }

    internal object? Convert(string name, object? value)
    {
        return _converters.TryGetValue(name, out Func<object?, object?>? converter)
        ? converter(value)
        : throw new InvalidOperationException($"Value converter '{name}' is not registered.");
    }

    internal object? CreateComponent(string tag, ComponentContext context)
    {
        return _components.TryGetValue(tag, out Func<ComponentContext, object>? factory) ? factory(context) : null;
    }

    internal void OnWindowEvent(
        ulong id,
        uint kind,
        string detail,
        Size size,
        WindowState state,
        ulong ticket)
    {
        if (!_windows.TryGetValue(id, out Window? window))
        {
            throw new InvalidOperationException($"Window {id} does not belong to this application.");
        }

        switch (kind)
        {
            case 1:
                window.OnSnapshot(size, state);
                window.OnOpened();
                break;
            case 2:
                _windows.Remove(id);
                window.OnClosed(CancellationReason.OwnerClosed);
                break;
            case 3:
                _windows.Remove(id);
                window.OnFailed(detail);
                break;
            case 4:
                window.OnSnapshot(size, state);
                break;
            case 5:
                window.OnClosePending();
                break;
            case 6:
                window.OnClosing(ticket);
                break;
            case 7:
                window.OnVetoed();
                break;
            default:
                throw new InvalidDataException($"Unknown window event {kind}.");
        }
    }

    internal void Report(Diagnostics.DomleafDiagnostic diagnostic)
    {
        DiagnosticReported?.Invoke(this, diagnostic);
    }

    /// <summary>
    /// Ends the message loop so that <see cref="Run"/> rethrows the exception.
    /// </summary>
    internal void Fail(Exception exception)
    {
        _failure ??= ExceptionDispatchInfo.Capture(exception);
        if (!_ended && !_stopping)
        {
            _stopping = true;
            Dispatcher.Stop();
            _core.Quit();
        }
    }

    internal void VerifyWaitActive()
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (_stopping || _ended)
        {
            throw new InvalidOperationException("The message loop has ended.");
        }
    }

    internal bool Stopping => _stopping || _ended;

    private void VerifyActive()
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        Dispatcher.VerifyAccess();
        if (_ended || _stopping)
        {
            throw new InvalidOperationException("The message loop has ended.");
        }
    }

    private void VerifyNotRunning()
    {
        if (_running)
        {
            throw new InvalidOperationException("Wait for Run to return before running or disposing the application.");
        }
    }

    private ExceptionDispatchInfo? End()
    {
        if (_ended)
        {
            return null;
        }

        _ended = true;
        PlatformPreferences.Stop();
        Dispatcher.Stop();
        Window[] open = [.. _windows.Values];
        _windows.Clear();
        ExceptionDispatchInfo? failure = null;
        foreach (Window window in open)
        {
            try
            {
                window.OnClosed();
            }
            catch (Exception exception)
            {
                failure ??= ExceptionDispatchInfo.Capture(exception);
            }
        }

        return failure;
    }
}