using Domleaf.Dom;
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
    public delegate* unmanaged<nint, NativeDiagnostic*, void> Report;
    public delegate* unmanaged<nint, void> DispatchPosted;
    public delegate* unmanaged<nint, ulong, uint, NativeStringView, double, double, uint, ulong, void> WindowEvent;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeWindowOptions
{
    public NativeStringView Title;
    public double Width;
    public double Height;
    public double MinWidth;
    public double MinHeight;
    public uint Chrome;
    public byte Resizable;
    public byte InitialState;
    public ulong Owner;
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

[StructLayout(LayoutKind.Sequential)]
internal struct NativeDiagnostic
{
    public Diagnostics.DiagnosticCode Code;
    public Diagnostics.DiagnosticSeverity Severity;
    public NativeStringView Message, ResourceUri, ComponentUri, BindingExpression, PropertyPath;
    public ulong WindowId, OperationId;
    public long NativeErrorCode;
    public byte HasNativeError;
}
