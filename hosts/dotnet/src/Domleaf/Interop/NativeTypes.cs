using System.Runtime.InteropServices;

namespace Domleaf.Interop;

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeBytes
{
    public byte* Data;
    public nuint Length;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeStringView
{
    public byte* Data;
    public nuint Length;
}

/// <summary>
/// The <c>DOMLEAF_VALUE_*</c> kinds of <see cref="NativeValue"/>.
/// </summary>
internal enum NativeValueKind : uint
{
    Null,
    Bool,
    Int,
    Float,
    Text,
    Object,
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeValue
{
    public NativeValueKind Kind;
    public byte Boolean;
    public long Integer;
    public double Number;
    public NativeStringView Text;
    public ulong Object;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeAttribute
{
    public NativeStringView Name;
    public NativeStringView Value;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeHostCallbacks
{
    public nint UserData;
    public delegate* unmanaged<nint, ulong, NativeStringView, NativeValue*, byte> GetProperty;
    public delegate* unmanaged<nint, ulong, NativeStringView, NativeValue*, byte> SetProperty;
    public delegate* unmanaged<nint, ulong, NativeValue*, byte*, byte> CanExecute;
    public delegate* unmanaged<nint, ulong, NativeValue*, NativeEvent*, nint, byte> Execute;
    public delegate* unmanaged<nint, NativeStringView, NativeValue*, NativeValue*, byte> Convert;
    public delegate* unmanaged<nint, ulong, long*, byte> ListLength;
    public delegate* unmanaged<nint, ulong, ulong, NativeValue*, byte> ListItem;
    public delegate* unmanaged<nint, ulong, NativeStringView*, byte> Display;
    public delegate* unmanaged<nint, ulong, ulong, byte*, byte> AreEqual;
    public delegate* unmanaged<nint, NativeStringView, NativeAttribute*, nuint, NativeValue*, byte> CreateComponent;
    public delegate* unmanaged<nint, ulong, void> Retain;
    public delegate* unmanaged<nint, ulong, void> Release;
    public delegate* unmanaged<nint, NativeStringView*, void> ErrorMessage;
    public delegate* unmanaged<nint, NativeStringView, NativeStringView*, byte*, byte> LoadResource;
    public delegate* unmanaged<nint, NativeStringView, void> Report;
    public delegate* unmanaged<nint, void> DispatchPosted;
    public delegate* unmanaged<nint, ulong, void> WindowClosed;
    public delegate* unmanaged<nint, ulong, nint, void> UpdateDom;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeWindowOptions
{
    public NativeStringView Title;
    public int Width;
    public int Height;
    public int MinWidth;
    public int MinHeight;
    public uint Chrome;
    public byte Resizable;
    public byte Maximized;
    public NativeStringView IconPath;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeNodes
{
    public ulong* Data;
    public nuint Length;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativePoint
{
    public double X, Y;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRect
{
    public double X, Y, Width, Height;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeEvent
{
    public NativeStringView Type, Key, Code, Text, Value;
    public ulong Target, CurrentTarget, PointerId;
    public uint Modifiers, Location, PointerType, Buttons, DeltaMode;
    public int Button;
    public double ClientX, ClientY, PageX, PageY, ScreenX, ScreenY, OffsetX, OffsetY;
    public double DeltaX, DeltaY, Pressure, TangentialPressure, TiltX, TiltY, Twist, Altitude, Azimuth;
    public byte Cancelable, DefaultPrevented, Repeat, IsComposing, IsPrimary;
}