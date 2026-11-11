using System.Text;
using Lavret.Diagnostics;
using Lavret.Windowing;

namespace Lavret.Interop;

/// <summary>
/// Owns the native engine and turns failing statuses into <see cref="CoreException"/>.
/// </summary>
internal sealed unsafe class NativeCore : IDisposable
{
    private const uint AbiVersion = 4;
    private const uint OkStatus = 0;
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
        Check(NativeMethods.New(&callbacks, &handle));
        _handle = handle;
    }

    /// <summary>
    /// Queues a window for the page; <paramref name="root"/> is 0 for a page without a model.
    /// </summary>
    public ulong OpenWindow(string html, string uri, ulong root, WindowOptions options)
    {
        using Utf8String htmlText = new(html);
        using Utf8String address = new(uri);
        using Utf8String title = new(options.Title);
        using Utf8String iconPath = new(options.IconPath);
        NativeWindowOptions native = new()
        {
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
        Check(NativeMethods.OpenWindow(_handle, htmlText.View, address.View, root, &native, &window));
        return window;
    }

    public void CloseWindow(ulong window) => Check(NativeMethods.CloseWindow(_handle, window));

    public void Run() => Check(NativeMethods.Run(_handle));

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
            string text = message.Data == null
                ? string.Empty
                : Encoding.UTF8.GetString(message.Data, (int)message.Length);
            throw new CoreException(status, text);
        }
        finally
        {
            NativeMethods.FreeBytes(message);
        }
    }
}