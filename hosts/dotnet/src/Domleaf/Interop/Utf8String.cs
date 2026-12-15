using System.Runtime.InteropServices;
using System.Text;

namespace Domleaf.Interop;

internal sealed unsafe class Utf8String : IDisposable
{
    private readonly nint _pointer;

    public Utf8String(string? value)
    {
        if (string.IsNullOrEmpty(value))
        {
            return;
        }

        Length = Encoding.UTF8.GetByteCount(value);
        _pointer = Marshal.StringToCoTaskMemUTF8(value);
    }

    public int Length
    {
        get;
    }

    public NativeStringView View => new()
    {
        Data = (byte*)_pointer,
        Length = (nuint)Length,
    };

    public void Dispose()
    {
        if (_pointer != 0)
        {
            Marshal.FreeCoTaskMem(_pointer);
        }
    }
}