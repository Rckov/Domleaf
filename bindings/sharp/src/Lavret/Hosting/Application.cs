using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using System.Text;
using Lavret.Components;
using Lavret.Interop;
using Lavret.Resources;
using Lavret.Windowing;

namespace Lavret.Hosting;

/// <summary>
/// The UI of one process: its windows, value converters, components and message loop.
/// </summary>
/// <remarks>
/// Create, use and dispose the application on one thread; other threads reach it through
/// <see cref="Dispatcher"/>. A process can create one application and run it once.
/// </remarks>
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
    /// Raised on the application thread for a binding that failed or a file that did not load.
    /// </summary>
    public event Action<string>? ProblemReported;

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
    /// Opens a window that shows a page from the resource provider bound to a model.
    /// </summary>
    /// <remarks>
    /// The window appears once <see cref="Run"/> processes the request.
    /// </remarks>
    public Window OpenWindow(string page, object? dataContext, WindowOptions? options = null)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        ArgumentException.ThrowIfNullOrWhiteSpace(page);
        string path = page.Replace('\\', '/').TrimStart('/');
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
        ulong root = dataContext is null ? 0 : _model.Objects.Add(dataContext);
        ulong id;
        try
        {
            id = _core.OpenWindow(html, ResourceScheme + path, root, options ?? new WindowOptions());
        }
        catch
        {
            if (root != 0)
            {
                _model.Objects.Release(root);
            }

            throw;
        }

        Window window = new(this, id);
        _windows.Add(id, window);
        return window;
    }

    /// <summary>
    /// Runs the message loop until every window is closed.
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

    internal void CloseWindow(Window window) => _core.CloseWindow(window.Id);

    internal void OnWindowClosed(ulong id)
    {
        if (!_windows.Remove(id, out Window? window))
        {
            throw new InvalidOperationException($"Window {id} does not belong to this application.");
        }

        window.OnClosed();
    }

    internal void Report(string problem) => ProblemReported?.Invoke(problem);

    /// <summary>
    /// Keeps the first exception of the message loop and closes every window so that
    /// <see cref="Run"/> returns and rethrows it.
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