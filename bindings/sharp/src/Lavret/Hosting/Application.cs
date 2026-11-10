using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using System.Text;
using Lavret.Components;
using Lavret.Diagnostics;
using Lavret.Interop;
using Lavret.Resources;
using Lavret.Windowing;

namespace Lavret.Hosting;

/// <summary>
/// The engine of one UI thread: its windows, value converters, components and message loop.
/// </summary>
/// <remarks>
/// Create, use and dispose the application on one thread; other threads reach it through
/// <see cref="Dispatcher"/>. Commands run while the engine is busy, so a command that opens or
/// closes windows posts that work through the dispatcher.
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
    private bool _running;
    private bool _disposed;

    public Application(IResourceProvider resources)
    {
        ArgumentNullException.ThrowIfNull(resources);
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
    /// Raised on the application thread for every diagnostic the engine reports.
    /// </summary>
    public event Action<Diagnostic>? DiagnosticReported;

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

        ulong document = _core.CreateDocument(Encoding.UTF8.GetString(bytes), ResourceScheme + path);
        Window window;
        try
        {
            if (dataContext is not null)
            {
                _core.Bind(document, _model.Objects.Add(dataContext));
            }

            ulong id = _core.CreateWindow(document, options ?? new WindowOptions());
            window = new Window(this, id, document);
            _windows.Add(id, window);
        }
        catch
        {
            _core.DestroyDocument(document);
            throw;
        }

        ReportDiagnostics();
        return window;
    }

    /// <summary>
    /// Runs the message loop until every window is closed.
    /// </summary>
    /// <exception cref="Exception">The first exception thrown by posted work or an event handler.</exception>
    public void Run()
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        if (_running)
        {
            throw new InvalidOperationException("The application is already running.");
        }

        _running = true;
        try
        {
            _core.Run();
        }
        finally
        {
            _running = false;
        }

        ThrowFailure();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        if (_running)
        {
            throw new InvalidOperationException("The application cannot be disposed while it runs.");
        }

        Dispatcher.Shutdown();
        _core.Dispose();
        _handle.Free();
        _model.Dispose();
        _windows.Clear();
        _disposed = true;
    }

    internal void CloseWindow(Window window)
    {
        _core.DestroyWindow(window.Id);
        if (!_running)
        {
            ThrowFailure();
        }
    }

    internal void OnWindowClosed(ulong id)
    {
        if (!_windows.Remove(id, out Window? window))
        {
            throw new InvalidOperationException($"Window {id} does not belong to this application.");
        }

        _core.DestroyDocument(window.Document);
        window.OnClosed();
    }

    internal void ReportDiagnostics()
    {
        List<Diagnostic> diagnostics = _core.DrainDiagnostics();
        for (int index = 0; index < diagnostics.Count; index++)
        {
            DiagnosticReported?.Invoke(diagnostics[index]);
        }
    }

    /// <summary>
    /// Keeps the first exception of the message loop and closes every window so that
    /// <see cref="Run"/> returns and rethrows it.
    /// </summary>
    internal void Fail(Exception exception)
    {
        _failure ??= ExceptionDispatchInfo.Capture(exception);
        if (!_running)
        {
            return;
        }

        foreach (Window window in new List<Window>(_windows.Values))
        {
            _core.DestroyWindow(window.Id);
        }
    }

    private void ThrowFailure()
    {
        ExceptionDispatchInfo? failure = _failure;
        _failure = null;
        failure?.Throw();
    }
}