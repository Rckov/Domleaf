using System.Reflection;
using Lavret.Binding;
using Lavret.Diagnostics;
using Lavret.Interop;
using Lavret.Resources;

namespace Lavret.Hosting;

public sealed class View : IDisposable
{
    private readonly NativeCore _core;
    private readonly ulong _document;
    private readonly IResourceProvider? _resources;
    private readonly List<Diagnostic> _diagnostics = [];
    private readonly HashSet<string> _registeredResources = new(StringComparer.Ordinal);
    private readonly BindingSet? _bindings;
    private volatile bool _needsResolve = true;
    private bool _disposed;

    private View(string html, string? css, string? source, ViewOptions options)
    {
        _resources = options.Resources;
        _core = new NativeCore();
        try
        {
            _document = _core.CreateDocument(html, css, source);
            if (options.DataContext is not null)
            {
                _bindings = new BindingSet(
                    _core,
                    _document,
                    options.DataContext,
                    _resources,
                    options.Components,
                    options.Converters,
                    source,
                    Invalidate);
                if (_bindings.Refresh())
                {
                    _needsResolve = true;
                }
            }

            Resolve(TimeSpan.Zero);
        }
        catch
        {
            _bindings?.Dispose();
            if (_document != 0)
            {
                _core.DestroyDocument(_document);
            }

            _core.Dispose();
            throw;
        }
    }

    public event Action? Invalidated;

    internal event Action<string>? WindowAction;

    public IReadOnlyList<Diagnostic> Diagnostics => _diagnostics;

    public IUiDispatcher? Dispatcher { get; internal set; }

    internal bool IsResolved => !_needsResolve;

    public static View FromEmbedded(Assembly assembly, string htmlName, ViewOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(assembly);
        ArgumentException.ThrowIfNullOrWhiteSpace(htmlName);
        options ??= new ViewOptions();
        IResourceProvider resources = options.Resources ?? new EmbeddedResourceProvider(assembly);
        string html = resources.ReadText(htmlName)
            ?? throw new FileNotFoundException($"Embedded page '{htmlName}' was not found.");
        ViewOptions resolved = new()
        {
            DataContext = options.DataContext,
            Resources = resources,
            Components = options.Components,
            Converters = options.Converters,
        };
        string path = htmlName.Replace('\\', '/').TrimStart('/');
        return new View(html, null, "memory:/" + path, resolved);
    }

    public static View FromMarkup(string html, string? css = null, ViewOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(html);
        return new View(html, css, "memory:/document.html", options ?? new ViewOptions());
    }

    internal ulong CreateSurface(nint window, uint width, uint height)
    {
        return _core.CreateSurface(window, width, height);
    }

    internal void Resize(ulong surface, int pixelWidth, int pixelHeight, double scale)
    {
        if (pixelWidth <= 0 || pixelHeight <= 0)
        {
            return;
        }

        _core.ResizeSurface(surface, (uint)pixelWidth, (uint)pixelHeight);
        _core.SetViewport(_document, pixelWidth / scale, pixelHeight / scale, scale);
        _needsResolve = true;
        Invalidate();
    }

    internal void Render(ulong surface, TimeSpan time)
    {
        ThrowIfDisposed();
        if (_bindings?.Refresh() == true)
        {
            _needsResolve = true;
        }

        if (_needsResolve)
        {
            Resolve(time);
        }

        try
        {
            _core.Render(_document, surface);
            _needsResolve = false;
        }
        catch
        {
            throw;
        }
        DrainDiagnostics();
    }

    internal void DestroySurface(ulong surface) => _core.DestroySurface(surface);

    internal void Dispatch(NativeInputEvent input, TimeSpan time)
    {
        ThrowIfDisposed();
        if (input.Kind != 0)
        {
            if (_bindings?.Refresh() == true)
            {
                _needsResolve = true;
            }

            if (_needsResolve)
            {
                Resolve(time);
            }
        }
        else if (_needsResolve)
        {
            return;
        }

        _core.Dispatch(_document, input);
        List<UiEvent> events = _core.DrainEvents();
        for (int index = 0; index < events.Count; index++)
        {
            UiEvent item = events[index];
            _bindings?.Dispatch(item);
            if (item.Kind == 0)
            {
                NodeSnapshot target = _core.Snapshot(_document, item.Target);
                for (int attributeIndex = 0; attributeIndex < target.Attributes.Count; attributeIndex++)
                {
                    KeyValuePair<string, string> attribute = target.Attributes[attributeIndex];
                    if (attribute.Key.Equals("window-action", StringComparison.OrdinalIgnoreCase))
                    {
                        WindowAction?.Invoke(attribute.Value);
                        break;
                    }
                }
            }
        }

        _needsResolve = true;
        _bindings?.Refresh();
        Invalidate();
    }

    internal void AdvanceAnimations(TimeSpan time)
    {
        if (_bindings?.Refresh() == true)
        {
            _needsResolve = true;
        }

        _needsResolve = true;
        Resolve(time);
        Invalidate();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _bindings?.Dispose();
        Dispatcher = null;
        _core.DestroyDocument(_document);
        _core.Dispose();
        _disposed = true;
    }

    private void Resolve(TimeSpan time)
    {
        while (true)
        {
            _core.Resolve(_document, time);
            _needsResolve = false;
            List<Diagnostic> diagnostics = _core.DrainDiagnostics();
            bool viewportChanged = _bindings?.UpdateViewport() == true;
            bool registered = false;
            for (int index = 0; index < diagnostics.Count; index++)
            {
                Diagnostic diagnostic = diagnostics[index];
                if (diagnostic.Code == 1
                    && diagnostic.Context.TryGetValue("uri", out string? uri)
                    && !_registeredResources.Contains(uri)
                    && _resources?.TryGet(uri, out Resource? resource) == true
                    && resource is not null)
                {
                    if (!string.Equals(resource.Uri, uri, StringComparison.Ordinal))
                    {
                        throw new InvalidOperationException(
                            $"Resource provider returned '{resource.Uri}' for requested URI '{uri}'.");
                    }

                    _core.Register(resource);
                    _registeredResources.Add(uri);
                    registered = true;
                }
                else
                {
                    _diagnostics.Add(diagnostic);
                }
            }

            if (!registered && !viewportChanged)
            {
                return;
            }
        }
    }

    private void DrainDiagnostics() => _diagnostics.AddRange(_core.DrainDiagnostics());

    private void Invalidate() => Invalidated?.Invoke();

    private void ThrowIfDisposed() => ObjectDisposedException.ThrowIf(_disposed, this);

    internal bool IsWindowDragRegion(double x, double y)
    {
        List<ulong> nodes = _core.HitTest(_document, x, y);
        for (int nodeIndex = 0; nodeIndex < nodes.Count; nodeIndex++)
        {
            NodeSnapshot node = _core.Snapshot(_document, nodes[nodeIndex]);
            bool drag = false;
            for (int attributeIndex = 0; attributeIndex < node.Attributes.Count; attributeIndex++)
            {
                KeyValuePair<string, string> attribute = node.Attributes[attributeIndex];
                if (attribute.Key.Equals("window-action", StringComparison.OrdinalIgnoreCase))
                {
                    return false;
                }

                if (attribute.Key.Equals("data-window-drag", StringComparison.OrdinalIgnoreCase))
                {
                    drag = true;
                }
            }

            if (drag)
            {
                return true;
            }
        }

        return false;
    }
}
