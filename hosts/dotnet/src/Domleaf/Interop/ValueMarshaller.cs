using System.Buffers;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using Domleaf.Binding;

namespace Domleaf.Interop;

/// <summary>
/// Converts values between the application and the engine and keeps the memory it hands out valid until the next callback.
/// </summary>
internal sealed unsafe class ValueMarshaller(ObjectRegistry objects) : IDisposable
{
    private byte* _scratch;
    private int _scratchCapacity;
    private MemoryHandle _pinned;

    public static string Decode(NativeStringView view)
    {
        return view.Data == null ? string.Empty : Encoding.UTF8.GetString(view.Data, checked((int)view.Length));
    }

    /// <summary>
    /// Releases the memory handed out during the previous callback.
    /// </summary>
    public void BeginCallback()
    {
        _pinned.Dispose();
        _pinned = default;
    }

    public NativeStringView Pin(ReadOnlyMemory<byte> content)
    {
        _pinned = content.Pin();
        return new NativeStringView { Data = (byte*)_pinned.Pointer, Length = (nuint)content.Length };
    }

    /// <summary>
    /// Converts a value for the engine; an object value carries one reference.
    /// </summary>
    public NativeValue ToNative(object? value)
    {
        return value switch
        {
            null => default,
            bool boolean => new NativeValue { Kind = NativeValueKind.Bool, Boolean = boolean ? (byte)1 : (byte)0 },
            string text => new NativeValue { Kind = NativeValueKind.Text, Text = Text(text) },
            char character => new NativeValue { Kind = NativeValueKind.Text, Text = Text(character.ToString()) },
            sbyte or byte or short or ushort or int or uint or long =>
                new NativeValue { Kind = NativeValueKind.Int, Integer = System.Convert.ToInt64(value, CultureInfo.InvariantCulture) },
            ulong number => new NativeValue { Kind = NativeValueKind.Int, Integer = checked((long)number) },
            float or double or decimal =>
                new NativeValue { Kind = NativeValueKind.Float, Number = System.Convert.ToDouble(value, CultureInfo.InvariantCulture) },
            _ => new NativeValue { Kind = NativeValueKind.Object, Object = objects.Add(value) },
        };
    }

    /// <summary>
    /// Converts a value from the engine; an integer that fits is an <see cref="int"/>.
    /// </summary>
    public object? FromNative(NativeValue* value)
    {
        return value->Kind switch
        {
            NativeValueKind.Null => null,
            NativeValueKind.Bool => value->Boolean != 0,
            NativeValueKind.Int => value->Integer is >= int.MinValue and <= int.MaxValue
                ? (object)(int)value->Integer
                : value->Integer,
            NativeValueKind.Float => value->Number,
            NativeValueKind.Text => Decode(value->Text),
            NativeValueKind.Object => objects.Get(value->Object),
            _ => throw new InvalidOperationException($"The engine passed an unknown value kind {value->Kind}."),
        };
    }

    public NativeStringView Text(string text)
    {
        int length = Encoding.UTF8.GetByteCount(text);
        if (length > _scratchCapacity)
        {
            _scratch = (byte*)NativeMemory.Realloc(_scratch, (nuint)length);
            _scratchCapacity = length;
        }

        Encoding.UTF8.GetBytes(text, new Span<byte>(_scratch, length));
        return new NativeStringView { Data = _scratch, Length = (nuint)length };
    }

    public void Dispose()
    {
        _pinned.Dispose();
        NativeMemory.Free(_scratch);
        _scratch = null;
        _scratchCapacity = 0;
    }
}