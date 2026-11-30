using Domleaf.Windowing;
using System.Text;

using System.Text.Unicode;

namespace Domleaf.Interop;

internal sealed unsafe partial class NativeCore : IDisposable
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
    public ulong OpenWindow(string uri, ulong root, WindowOptions window)
    {
        using Utf8String address = new(uri);
        using Utf8String title = new(window.Title);
        using Utf8String iconPath = new(window.IconPath);
        NativeWindowOptions native = new()
        {
            Title = title.View,
            Width = window.ClientSize.Width,
            Height = window.ClientSize.Height,
            MinWidth = window.MinClientSize.Width,
            MinHeight = window.MinClientSize.Height,
            Chrome = (uint)window.Chrome,
            Resizable = window.Resizable ? (byte)1 : (byte)0,
            InitialState = (byte)window.InitialState,
            Owner = window.Owner?.Id ?? 0,
            IconPath = iconPath.View,
        };
        ulong id = 0;
        Check(NativeMethods.OpenWindow(_handle, address.View, root, &native, &id));

        return id;
    }


    internal void SetWindowTitle(ulong id, string title)
    {
        using Utf8String value = new(title);
        Check(NativeMethods.SetWindowTitle(_handle, id, value.View));
    }

    internal void ResizeWindow(ulong id, Size size)
    {
        Check(NativeMethods.ResizeWindow(_handle, id, size.Width, size.Height));
    }

    internal void SetWindowState(ulong id, WindowState state)
    {
        Check(NativeMethods.SetWindowState(_handle, id, (uint)state));
    }

    internal void Vote(ulong window, ulong ticket, bool allow)
    {
        Check(NativeMethods.Vote(_handle, window, ticket, allow ? (byte)1 : (byte)0));
    }

    public void Run()
    {
        Check(NativeMethods.Run(_handle));
    }

    public void Quit()
    {
        Check(NativeMethods.Quit(_handle));
    }

    public void ModelChanged(ulong target, string? property)
    {
        int capacity = Encoding.UTF8.GetMaxByteCount(property?.Length ?? 0);
        Span<byte> buffer = capacity <= StackNameLength ? stackalloc byte[capacity] : new byte[capacity];
        int length = Encoding.UTF8.GetBytes(property, buffer);
        fixed (byte* data = buffer)
        {
            NativeStringView view = new()
            {
                Data = length == 0 ? null : data,
                Length = (nuint)length
            };
            Check(NativeMethods.ModelChanged(_handle, target, view));
        }
    }
    public bool TryWake()
    {
        uint status = NativeMethods.Wake(_handle);
        if (status == (uint)DomleafErrorCode.InvalidState)
        {
            return false;
        }

        Check(status);
        return true;
    }

    public void Dispose()
    {
        if (_handle == 0)
        {
            return;
        }

        lock (_operationGate)
        {
            Check(NativeMethods.Free(_handle));
            _handle = 0;
        }
    }

    internal static void Check(uint status)
    {
        if (status == OkStatus)
        {
            return;
        }

        NativeBytes message = NativeMethods.LastErrorMessage();
        long nativeCode = 0;
        bool hasNativeCode = NativeMethods.LastNativeError(&nativeCode) != 0;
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
                var code => new DomleafException(code, text, hasNativeCode ? nativeCode : null),
            };
        }
        finally
        {
            NativeMethods.FreeBytes(message);
        }
    }
}
