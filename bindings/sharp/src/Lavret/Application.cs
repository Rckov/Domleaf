using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using System.Text;
using Lavret.Interop;

namespace Lavret;

/// <summary>
/// The user interface of a process: its windows and its message loop.
/// </summary>
public sealed class Application : IDisposable
{
    private const string ResourceScheme = "memory:/";

    private readonly IResourceProvider _resources;
    private readonly ModelHost _model;
    private readonly GCHandle _handle;
    private readonly NativeCore _core;
    private readonly Dictionary<ulong, Window> _windows = [];
    private ExceptionDispatchInfo? _failure;
    private bool _disposed;

    /// <summary>
    /// Creates the application on the calling thread, which becomes its UI thread.
    /// </summary>
    /// <exception cref="InvalidOperationException">The thread is not a single-threaded apartment.</exception>
    /// <exception cref="EngineException">The process already created an application.</exception>
    public Application(IResourceProvider resources)
    {
        ArgumentNullException.ThrowIfNull(resources);
        if (Thread.CurrentThread.GetApartmentState() != ApartmentState.STA)
        {
            throw new InvalidOperationException(
                "The application needs a single-threaded apartment; mark Main with [STAThread].");
        }

        _resources = resources;
        Dispatcher = new Dispatcher();
        _model = new ModelHost(this, resources, Dispatcher);
        _handle = GCHandle.Alloc(_model);
        try
        {
            _core = new NativeCore(_model.CreateCallbacks(GCHandle.ToIntPtr(_handle)));
        }
        catch
        {
            _handle.Free();
            _model.Dispose();
            throw;
        }

        Dispatcher.Start(_core);
    }

    /// <summary>
    /// Raised on the UI thread for a binding that failed or a file that did not load.
    /// </summary>
    public event EventHandler<string>? ProblemReported;

    public Dispatcher Dispatcher { get; }

    /// <summary>
    /// Registers a converter that pages apply with <c>{Value | name}</c>.
    /// </summary>
    public void AddConverter(string name, Func<object?, object?> converter)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentNullException.ThrowIfNull(converter);
        _model.AddConverter(name, converter);
    }

    /// <summary>
    /// Registers the factory of the model bound to each element with the component tag.
    /// </summary>
    public void AddComponent(string tag, Func<ComponentContext, object> factory)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(tag);
        ArgumentNullException.ThrowIfNull(factory);
        _model.AddComponent(tag, factory);
    }

    /// <summary>
    /// Opens a window; call it on the UI thread.
    /// </summary>
    /// <exception cref="FileNotFoundException">The resource provider has no such page.</exception>
    /// <exception cref="InvalidOperationException">The window is already open.</exception>
    public void Show(Window window)
    {
        ArgumentNullException.ThrowIfNull(window);
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (window.IsOpen)
        {
            throw new InvalidOperationException("The window is already open.");
        }

        string path = window.Page.Replace('\\', '/').TrimStart('/');
        if (!_resources.TryLoad(path, out ReadOnlyMemory<byte> content))
        {
            throw new FileNotFoundException($"Page '{path}' was not found.", path);
        }

        ReadOnlySpan<byte> bytes = content.Span;
        if (bytes.StartsWith(Encoding.UTF8.Preamble))
        {
            bytes = bytes[Encoding.UTF8.Preamble.Length..];
        }

        string html = Encoding.UTF8.GetString(bytes);
        ulong root = window.DataContext is null ? 0 : _model.Objects.Add(window.DataContext);
        ulong id;
        try
        {
            id = _core.OpenWindow(html, ResourceScheme + path, root, window);
        }
        catch
        {
            if (root != 0)
            {
                _model.Objects.Release(root);
            }

            throw;
        }

        window.Open(this, id);
        _windows.Add(id, window);
    }

    /// <summary>
    /// Runs the message loop until every window is closed; an application runs once.
    /// </summary>
    /// <exception cref="Exception">The first exception thrown by a command, posted work or an event handler.</exception>
    public void Run()
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        SynchronizationContext? previous = SynchronizationContext.Current;
        SynchronizationContext.SetSynchronizationContext(Dispatcher.Context);
        try
        {
            _core.Run();
        }
        finally
        {
            SynchronizationContext.SetSynchronizationContext(previous);
        }

        _failure?.Throw();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        Dispatcher.Shutdown();
        _core.Dispose();
        _handle.Free();
        _model.Dispose();
        _windows.Clear();
        _disposed = true;
    }

    internal void Close(Window window) => _core.CloseWindow(window.Id);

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
        foreach (Window window in _windows.Values)
        {
            _core.CloseWindow(window.Id);
        }
    }
}