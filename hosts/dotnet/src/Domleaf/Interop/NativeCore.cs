using System.Text;

using System.Text.Unicode;

namespace Domleaf.Interop;

/// <summary>
/// Owns the native engine and turns failing statuses into <see cref="DomleafException"/>.
/// </summary>
internal sealed unsafe class NativeCore : IDisposable
{
    private const uint AbiVersion = 8;
    private const uint OkStatus = 0;
    private const int StackNameLength = 256;

    private nint _handle;

    public NativeCore(NativeHostCallbacks callbacks)
    {
        uint actualVersion = NativeMethods.AbiVersion();
        if (actualVersion != AbiVersion)
        {
            throw new DomleafException(DomleafErrorCode.AbiMismatch,
                $"Native ABI version {actualVersion} is incompatible with required version {AbiVersion}.");
        }

        nint handle = 0;
        Check(NativeMethods.New(&callbacks, &handle));
        _handle = handle;
    }

    /// <summary>
    /// Opens a window for a page; <paramref name="root"/> is 0 for a page without a model.
    /// </summary>
    public ulong OpenWindow(ReadOnlySpan<byte> html, string uri, ulong root, Window window)
    {
        if (!Utf8.IsValid(html))
        {
            html = Encoding.UTF8.GetBytes(Encoding.UTF8.GetString(html));
        }

        using Utf8String address = new(uri);
        using Utf8String title = new(window.Title);
        using Utf8String iconPath = new(window.IconPath);
        NativeWindowOptions native = new()
        {
            Title = title.View,
            Width = window.Width,
            Height = window.Height,
            MinWidth = window.MinWidth,
            MinHeight = window.MinHeight,
            Chrome = (uint)window.Chrome,
            Resizable = window.Resizable ? (byte)1 : (byte)0,
            Maximized = window.StartMaximized ? (byte)1 : (byte)0,
            IconPath = iconPath.View,
        };
        ulong id = 0;
        fixed (byte* data = html)
        {
            NativeStringView markup = new() { Data = data, Length = (nuint)html.Length };
            Check(NativeMethods.OpenWindow(_handle, markup, address.View, root, &native, &id));
        }

        return id;
    }

    public void UpdateDom(ulong window, ulong request) => Check(NativeMethods.UpdateDom(_handle, window, request));

    internal void RequestClipboard(ulong window, ulong request, string? text)
    {
        try
        {
            if (text is null)
            {
                Check(NativeMethods.ClipboardGetText(_handle, window, request, &HostCallbacks.ClipboardResult));
            }
            else
            {
                using Utf8String value = new(text);
                Check(NativeMethods.ClipboardSetText(_handle, window, request, value.View, &HostCallbacks.ClipboardResult));
            }
        }
        catch (EntryPointNotFoundException error)
        {
            throw new NotSupportedException("This native Domleaf engine does not provide text clipboard access.", error);
        }
    }

    public void CloseWindow(ulong window) => Check(NativeMethods.CloseWindow(_handle, window));

    public void Run() => Check(NativeMethods.Run(_handle));

    /// <summary>
    /// Ends the message loop; any thread may call it.
    /// </summary>
    public void Quit() => Check(NativeMethods.Quit(_handle));

    /// <summary>
    /// Reports a changed property; any thread may call it.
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
    /// Asks the UI thread to run posted work; any thread may call it.
    /// </summary>
    public void Wake() => Check(NativeMethods.Wake(_handle));

    public void Dispose()
    {
        if (_handle == 0)
        {
            return;
        }

        nint handle = _handle;
        Check(NativeMethods.Free(handle));
        _handle = 0;
    }

    internal static void Check(uint status)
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
            throw (DomleafErrorCode)status switch
            {
                DomleafErrorCode.InvalidArgument => new ArgumentException(text),
                DomleafErrorCode.InvalidState or DomleafErrorCode.WrongThread => new InvalidOperationException(text),
                DomleafErrorCode.Disposed => new ObjectDisposedException(nameof(Application), text),
                var code => new DomleafException(code, text),
            };
        }
        finally
        {
            NativeMethods.FreeBytes(message);
        }
    }
}