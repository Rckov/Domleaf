using System.Text;
using Lavret.Diagnostics;
using Lavret.Windowing;

namespace Lavret.Interop;

/// <summary>
/// Owns one native engine and turns failing statuses into <see cref="CoreException"/>.
/// </summary>
internal sealed unsafe class NativeCore : IDisposable
{
    private const uint AbiVersion = 3;
    private const uint OkStatus = 0;
    private const uint HighPerformance = 1;
    private const uint LightColorScheme = 0;
    private const int StackNameLength = 256;

    private nint _handle;

    public NativeCore(NativeHostCallbacks callbacks)
    {
        uint actualVersion = NativeMethods.AbiVersion();
        if (actualVersion != AbiVersion)
        {
            throw new InvalidOperationException(
                $"Native ABI version {actualVersion} is incompatible with required version {AbiVersion}.");
        }

        nint handle = 0;
        NativeOptions options = new() { Size = (uint)sizeof(NativeOptions), PowerPreference = HighPerformance };
        Check(NativeMethods.New(&options, &handle));
        _handle = handle;
        callbacks.Size = (uint)sizeof(NativeHostCallbacks);
        try
        {
            Check(NativeMethods.SetHostCallbacks(_handle, &callbacks));
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    public ulong CreateDocument(string html, string baseResourceUri)
    {
        using Utf8String htmlText = new(html);
        using Utf8String baseUri = new(baseResourceUri);
        NativeDocumentSource source = new()
        {
            Html = htmlText.View,
            BaseResourceUri = baseUri.View,
        };
        // The window sets the real viewport before the first resolve.
        NativeViewport viewport = new()
        {
            Width = 1,
            Height = 1,
            ScaleFactor = 1,
            ColorScheme = LightColorScheme,
        };
        ulong document = 0;
        Check(NativeMethods.CreateDocument(_handle, source, viewport, &document));
        return document;
    }

    public void DestroyDocument(ulong document) => Check(NativeMethods.DestroyDocument(_handle, document));

    public void Bind(ulong document, ulong root) => Check(NativeMethods.BindDocument(_handle, document, root));

    /// <summary>
    /// Reports a changed property; callable from any thread while the engine is alive.
    /// </summary>
    public void ModelChanged(ulong target, string? property)
    {
        int capacity = Encoding.UTF8.GetMaxByteCount(property?.Length ?? 0);
        Span<byte> buffer = capacity <= StackNameLength ? stackalloc byte[capacity] : new byte[capacity];
        int length = Encoding.UTF8.GetBytes(property, buffer);
        fixed (byte* data = buffer)
        {
            NativeStringView view = new() { Data = length == 0 ? null : data, Length = (nuint)length };
            Check(NativeMethods.ModelChanged(_handle, target, view));
        }
    }

    /// <summary>
    /// Asks the engine thread to run posted work; callable from any thread while the engine is alive.
    /// </summary>
    public void Wake() => Check(NativeMethods.Wake(_handle));

    public ulong CreateWindow(ulong document, WindowOptions options)
    {
        using Utf8String title = new(options.Title);
        using Utf8String iconPath = new(options.IconPath);
        NativeWindowOptions native = new()
        {
            Size = (uint)sizeof(NativeWindowOptions),
            Title = title.View,
            Width = options.Width,
            Height = options.Height,
            MinWidth = options.MinWidth,
            MinHeight = options.MinHeight,
            Chrome = (uint)options.Chrome,
            Resizable = options.Resizable ? (byte)1 : (byte)0,
            Maximized = options.StartMaximized ? (byte)1 : (byte)0,
            IconPath = iconPath.View,
        };
        ulong window = 0;
        Check(NativeMethods.CreateWindow(_handle, document, &native, &window));
        return window;
    }

    public void DestroyWindow(ulong window) => Check(NativeMethods.DestroyWindow(_handle, window));

    public void Run() => Check(NativeMethods.Run(_handle));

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
                    (DiagnosticCode)item.Code,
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

        nint handle = _handle;
        _handle = 0;
        Check(NativeMethods.Free(handle));
    }

    private void Check(uint status)
    {
        if (status == OkStatus)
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

    private string Decode(NativeBytes value) =>
        value.Data == null ? string.Empty : Encoding.UTF8.GetString(value.Data, (int)value.Length);
}