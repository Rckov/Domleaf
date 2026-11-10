using System.Text;
using Lavret.Diagnostics;
using Lavret.Resources;

namespace Lavret.Interop;

internal sealed unsafe class NativeCore : IDisposable
{
    private const uint AbiVersion = 3;
    private const uint DocumentFailureStatus = 12;
    private const uint NoFrameStatus = 20;

    private readonly int _threadId = Environment.CurrentManagedThreadId;
    private nint _handle;

    public NativeCore()
    {
        uint actualVersion = NativeMethods.AbiVersion();
        if (actualVersion != AbiVersion)
        {
            throw new InvalidOperationException(
                $"Native ABI version {actualVersion} is incompatible with required version {AbiVersion}.");
        }

        nint handle = 0;
        NativeOptions options = new() { Size = (uint)sizeof(NativeOptions), PowerPreference = 1 };
        Check(NativeMethods.New(&options, &handle));
        _handle = handle;
    }

    public ulong CreateDocument(string html, string? css, string? baseResourceUri)
    {
        CheckThread();
        using Utf8String htmlText = new(html);
        using Utf8String styleText = new(css);
        using Utf8String baseUri = new(baseResourceUri);
        NativeStringView style = styleText.View;
        NativeDocumentSource source = new()
        {
            Html = htmlText.View,
            AuthorCss = css is null ? null : &style,
            AuthorCssLength = css is null ? 0u : 1u,
            BaseResourceUri = baseUri.View,
        };
        NativeViewport viewport = new()
        {
            Width = 1,
            Height = 1,
            ScaleFactor = 1,
            ColorScheme = 0,
        };
        ulong document = 0;
        Check(NativeMethods.CreateDocument(_handle, source, viewport, &document));
        return document;
    }

    public void DestroyDocument(ulong document)
    {
        CheckThread();
        Check(NativeMethods.DestroyDocument(_handle, document));
    }

    public void Register(Resource resource)
    {
        CheckThread();
        using Utf8String uri = new(resource.Uri);
        ReadOnlySpan<byte> content = resource.Content.Span;
        fixed (byte* data = content)
        {
            NativeResourceSource source = new()
            {
                Uri = uri.View,
                Kind = (uint)resource.Kind,
                Data = data,
                Length = (nuint)content.Length,
            };
            ulong handle = 0;
            Check(NativeMethods.RegisterResource(_handle, source, &handle));
        }
    }

    public ulong Root(ulong document)
    {
        ulong root = 0;
        Check(NativeMethods.DocumentRoot(_handle, document, &root));
        return root;
    }

    public NodeSnapshot Snapshot(ulong document, ulong node)
    {
        NativeNodeSnapshot snapshot = default;
        Check(NativeMethods.SnapshotNode(_handle, document, node, &snapshot));
        try
        {
            List<KeyValuePair<string, string>> attributes = new((int)snapshot.AttributesLength);
            for (nuint index = 0; index < snapshot.AttributesLength; index++)
            {
                NativeNodeAttribute attribute = snapshot.Attributes[index];
                attributes.Add(new KeyValuePair<string, string>(
                    Decode(attribute.Name),
                    Decode(attribute.Value)));
            }

            List<ulong> children = new((int)snapshot.Children.Length);
            for (nuint index = 0; index < snapshot.Children.Length; index++)
            {
                children.Add(snapshot.Children.Data[index]);
            }

            return new NodeSnapshot(
                snapshot.Kind,
                Decode(snapshot.Name),
                Decode(snapshot.Text),
                attributes,
                children);
        }
        finally
        {
            NativeMethods.FreeNodeSnapshot(snapshot);
        }
    }

    public void ReplaceText(ulong document, ulong node, string text)
    {
        using Utf8String value = new(text);
        Check(NativeMethods.ReplaceText(_handle, document, node, value.View));
    }

    public ulong CreateElement(ulong document, string name)
    {
        using Utf8String value = new(name);
        ulong node = 0;
        Check(NativeMethods.CreateElement(_handle, document, value.View, &node));
        return node;
    }

    public ulong CreateText(ulong document, string text)
    {
        using Utf8String value = new(text);
        ulong node = 0;
        Check(NativeMethods.CreateText(_handle, document, value.View, &node));
        return node;
    }

    public void Append(ulong document, ulong parent, ulong child) =>
        Check(NativeMethods.AppendNode(_handle, document, parent, child));

    public void InsertBefore(ulong document, ulong anchor, ulong node) =>
        Check(NativeMethods.InsertBefore(_handle, document, anchor, node));

    public void Move(ulong document, ulong node, ulong parent, ulong before) =>
        Check(NativeMethods.MoveNode(_handle, document, node, parent, before));

    public void Remove(ulong document, ulong node) => Check(NativeMethods.RemoveNode(_handle, document, node));

    public void SetAttribute(ulong document, ulong node, string name, string value)
    {
        using Utf8String attributeName = new(name);
        using Utf8String attributeValue = new(value);
        Check(NativeMethods.SetAttribute(_handle, document, node, attributeName.View, attributeValue.View));
    }

    public void RemoveAttribute(ulong document, ulong node, string name)
    {
        using Utf8String attributeName = new(name);
        Check(NativeMethods.RemoveAttribute(_handle, document, node, attributeName.View));
    }

    public void SetViewport(ulong document, double width, double height, double scale)
    {
        NativeViewport viewport = new()
        {
            Width = width,
            Height = height,
            ScaleFactor = scale,
            ColorScheme = 0,
        };
        Check(NativeMethods.SetViewport(_handle, document, viewport));
    }

    public void Resolve(ulong document, TimeSpan time)
    {
        ulong nanoseconds = checked((ulong)time.Ticks * 100);
        Check(NativeMethods.ResolveDocument(_handle, document, nanoseconds));
    }

    public bool TryBorderBox(ulong document, ulong node, out NativeRect rect)
    {
        NativeRect value = default;
        uint status = NativeMethods.BorderBox(_handle, document, node, &value);
        if (status == DocumentFailureStatus)
        {
            rect = default;
            return false;
        }

        Check(status);
        rect = value;
        return true;
    }

    public bool TryScrollport(ulong document, ulong node, out NativeRect rect)
    {
        NativeRect value = default;
        uint status = NativeMethods.Scrollport(_handle, document, node, &value);
        if (status == DocumentFailureStatus)
        {
            rect = default;
            return false;
        }

        Check(status);
        rect = value;
        return true;
    }

    public List<ulong> HitTest(ulong document, double x, double y)
    {
        NativeHandleArray handles = default;
        Check(NativeMethods.HitTest(_handle, document, new NativePoint { X = x, Y = y }, &handles));
        try
        {
            List<ulong> result = new((int)handles.Length);
            for (nuint index = 0; index < handles.Length; index++)
            {
                result.Add(handles.Data[index]);
            }

            return result;
        }
        finally
        {
            NativeMethods.FreeHandles(handles);
        }
    }

    public ulong CreateSurface(nint window, uint width, uint height)
    {
        ulong surface = 0;
        Check(NativeMethods.CreateWin32Surface(_handle, window, width, height, &surface));
        return surface;
    }

    public void ResizeSurface(ulong surface, uint width, uint height) =>
        Check(NativeMethods.ResizeSurface(_handle, surface, width, height));

    public void DestroySurface(ulong surface) => Check(NativeMethods.DestroySurface(_handle, surface));

    public void Render(ulong document, ulong surface)
    {
        NativeRenderResult result = default;
        uint status = NativeMethods.RenderSurface(_handle, document, surface, &result);
        if (status != NoFrameStatus)
        {
            Check(status);
        }
    }

    public void Dispatch(ulong document, NativeInputEvent input) =>
        Check(NativeMethods.DispatchInput(_handle, document, input));

    public List<UiEvent> DrainEvents()
    {
        NativeUiEventArray events = default;
        Check(NativeMethods.DrainUiEvents(_handle, &events));
        try
        {
            List<UiEvent> result = new((int)events.Length);
            for (nuint index = 0; index < events.Length; index++)
            {
                NativeUiEvent item = events.Data[index];
                result.Add(new UiEvent(item.Target, item.Kind, item.DataKind == 0 ? null : Decode(item.Text)));
            }

            return result;
        }
        finally
        {
            NativeMethods.FreeUiEvents(events);
        }
    }

    public List<Diagnostic> DrainDiagnostics()
    {
        NativeDiagnosticArray diagnostics = default;
        Check(NativeMethods.DrainDiagnostics(_handle, &diagnostics));
        try
        {
            List<Diagnostic> result = new((int)diagnostics.Length);
            for (nuint index = 0; index < diagnostics.Length; index++)
            {
                NativeDiagnostic item = diagnostics.Data[index];
                Dictionary<string, string> context = new((int)item.ContextLength, StringComparer.Ordinal);
                for (nuint contextIndex = 0; contextIndex < item.ContextLength; contextIndex++)
                {
                    NativeDiagnosticContext pair = item.Context[contextIndex];
                    context.Add(Decode(pair.Key), Decode(pair.Value));
                }

                result.Add(new Diagnostic(
                    item.Code,
                    (DiagnosticSeverity)item.Severity,
                    Decode(item.Message),
                    context));
            }

            return result;
        }
        finally
        {
            NativeMethods.FreeDiagnostics(diagnostics);
        }
    }

    public void Dispose()
    {
        if (_handle == 0)
        {
            return;
        }

        CheckThread();
        nint handle = _handle;
        _handle = 0;
        Check(NativeMethods.Free(handle));
    }

    private void Check(uint status)
    {
        if (status == 0)
        {
            return;
        }

        NativeBytes message = NativeMethods.LastErrorMessage();
        try
        {
            throw new CoreException(status, Decode(message));
        }
        finally
        {
            NativeMethods.FreeBytes(message);
        }
    }

    private void CheckThread()
    {
        if (Environment.CurrentManagedThreadId != _threadId)
        {
            throw new InvalidOperationException("The view must be used on its owning thread.");
        }
    }

    private string Decode(NativeBytes value) =>
        value.Data == null ? string.Empty : Encoding.UTF8.GetString(value.Data, (int)value.Length);
}
