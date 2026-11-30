using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using System.Text;
using Domleaf.Binding;
using Domleaf.Interop;

namespace Domleaf;

/// <summary>
/// The user interface of a process: its windows and its message loop.
/// </summary>
public sealed class Application : IDisposable
{
    private readonly Dictionary<string, Func<object?, object?>> _converters = [with(StringComparer.Ordinal)];
    private readonly Dictionary<string, Func<ComponentContext, object>> _components = [with(StringComparer.OrdinalIgnoreCase)];
    private readonly Dictionary<ulong, Window> _windows = [];
    private readonly Dictionary<ulong, Action<Document>> _domUpdates = [];
    private ulong _lastDomRequest;
    private readonly HostCallbacks _callbacks;
    private readonly GCHandle _handle;
    private readonly NativeCore _core;
    private ExceptionDispatchInfo? _failure;
    private bool _running;
    private readonly HashSet<Window> _openingWindows = [];
    private bool _disposing;
    private bool _ended;
    private bool _stopping;
    private bool _disposed;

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
    /// <exception cref="InvalidOperationException">On Windows the calling thread must be a single-threaded apartment. On other desktop platforms create the application on the process main thread.</exception>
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
        Dispatcher = new Dispatcher();
        Objects = new ObjectRegistry(Dispatcher);
        _callbacks = new HostCallbacks(this);
        _handle = GCHandle.Alloc(_callbacks);
        try
        {
            _core = new NativeCore(_callbacks.CreateTable(GCHandle.ToIntPtr(_handle)));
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
    public event EventHandler<string>? ProblemReported;

    public Dispatcher Dispatcher { get; }

    /// <summary>Queries currently available services on the UI thread. Cancellation or application
    /// shutdown ends the wait with a canceled task. The snapshot describes this engine only.</summary>
    public Task<Desktop.PlatformCapabilities> GetCapabilitiesAsync(CancellationToken cancellationToken = default)
    {
        VerifyActive();
        return _core.GetCapabilitiesAsync(cancellationToken);
    }

    internal IResourceProvider Resources { get; }

    internal ObjectRegistry Objects { get; }

    /// <summary>
    /// Registers a converter that pages apply with <c>{Value | name}</c>; a name registers once. Call on the UI thread before the message loop ends.
    /// </summary>
    /// <exception cref="ArgumentException">A converter with the name is already registered.</exception>
    public void AddConverter(string name, Func<object?, object?> converter)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentNullException.ThrowIfNull(converter);
        VerifyActive();
        _converters.Add(name, converter);
    }

    /// <summary>
    /// Registers the factory of the model bound to each element with the tag; tags ignore case and register once. Call on the UI thread before the message loop ends.
    /// </summary>
    /// <exception cref="ArgumentException">A component with the tag is already registered.</exception>
    public void AddComponent(string tag, Func<ComponentContext, object> factory)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(tag);
        ArgumentNullException.ThrowIfNull(factory);
        VerifyActive();
        _components.Add(tag, factory);
    }

    /// <summary>
    /// Opens a window; call it on the UI thread before the message loop ends.
    /// </summary>
    /// <exception cref="FileNotFoundException">The resource provider has no such page.</exception>
    /// <exception cref="InvalidOperationException">The window is open or opening, the call is not on the UI thread or the message loop has ended.</exception>
    public void Show(Window window)
    {
        ArgumentNullException.ThrowIfNull(window);
        VerifyActive();
        if (window.IsOpen || !_openingWindows.Add(window))
        {
            throw new InvalidOperationException("The window is already open or opening.");
        }

        try
        {
            ShowWindow(window);
        }
        finally
        {
            _openingWindows.Remove(window);
        }
    }

    private void ShowWindow(Window window)
    {
        string path = window.Page.Replace('\\', '/').TrimStart('/');
        if (!Resources.TryLoad(path, out ReadOnlyMemory<byte> content))
        {
            throw new FileNotFoundException($"Page '{path}' was not found.", path);
        }

        ReadOnlySpan<byte> bytes = content.Span;
        if (bytes.StartsWith(Encoding.UTF8.Preamble))
        {
            bytes = bytes[Encoding.UTF8.Preamble.Length..];
        }

        ulong root = window.DataContext is null ? 0 : Objects.Add(window.DataContext);
        ulong id;
        try
        {
            id = _core.OpenWindow(bytes, ResourceAddress.For(path), root, window);
        }
        catch
        {
            if (root != 0)
            {
                Objects.Release(root);
            }

            throw;
        }

        window.Open(this, id);
        _windows.Add(id, window);
    }

    /// <summary>
    /// Runs until no windows or queued requests remain, Quit is requested, or a failure ends the loop, then closes the windows still open.
    /// </summary>
    /// <exception cref="InvalidOperationException">The call is not on the UI thread, Show or Run is active, or the message loop has already run.</exception>
    /// <exception cref="Exception">The first exception thrown by a command, posted work or an event handler.</exception>
    public void Run()
    {
        VerifyActive();
        VerifyNotRunning();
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
    }

    /// <summary>
    /// Ends the message loop if it has not ended and releases the engine; call it on the UI thread.
    /// </summary>
    /// <exception cref="InvalidOperationException">The call is not on the UI thread or Show or Run is active.</exception>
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

    internal NativeCore GetClipboardCore()
    {
        VerifyActive();
        return _core;
    }



    internal void Close(Window window)
    {
        Dispatcher.VerifyAccess();
        _core.CloseWindow(window.Id);
    }

    internal void UpdateDom(Window window, Action<Document> update)
    {
        VerifyActive();
        ulong request = checked(++_lastDomRequest);
        _domUpdates.Add(request, update);
        try
        {
            _core.UpdateDom(window.Id, request);
        }
        catch
        {
            _domUpdates.Remove(request);
            throw;
        }
    }

    internal void OnUpdateDom(ulong request, nint handle)
    {
        if (!_domUpdates.Remove(request, out Action<Document>? update) || handle == 0)
        {
            return;
        }

        Document document = new(handle);
        try
        {
            update(document);
        }
        finally
        {
            document.End();
        }
    }

    internal object? Convert(string name, object? value) => _converters.TryGetValue(name, out Func<object?, object?>? converter)
        ? converter(value)
        : throw new InvalidOperationException($"Value converter '{name}' is not registered.");

    internal object? CreateComponent(string tag, ComponentContext context) =>
        _components.TryGetValue(tag, out Func<ComponentContext, object>? factory) ? factory(context) : null;

    internal void OnWindowClosed(ulong id)
    {
        if (!_windows.Remove(id, out Window? window))
        {
            throw new InvalidOperationException($"Window {id} does not belong to this application.");
        }

        window.OnClosed();
    }

    internal void Report(string problem) => ProblemReported?.Invoke(this, problem);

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
        if (_running || _openingWindows.Count != 0)
        {
            throw new InvalidOperationException("Wait for Show and Run to return before running or disposing the application.");
        }
    }

    private ExceptionDispatchInfo? End()
    {
        if (_ended)
        {
            return null;
        }

        _ended = true;
        Dispatcher.Stop();
        _domUpdates.Clear();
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