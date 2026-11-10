using System.Runtime.InteropServices;

namespace Lavret.Interop;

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

[StructLayout(LayoutKind.Sequential)]
internal struct NativeOptions
{
    public uint Size;
    public uint PowerPreference;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeDocumentSource
{
    public NativeStringView Html;
    public NativeStringView* AuthorCss;
    public nuint AuthorCssLength;
    public NativeStringView BaseResourceUri;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeViewport
{
    public double Width;
    public double Height;
    public double ScaleFactor;
    public uint ColorScheme;
}

/// <summary>
/// The <c>ENGINE_VALUE_*</c> kinds of <see cref="NativeValue"/>.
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
    public uint Size;
    public nint UserData;
    public delegate* unmanaged<nint, ulong, NativeStringView, NativeValue*, byte> GetProperty;
    public delegate* unmanaged<nint, ulong, NativeStringView, NativeValue*, byte> SetProperty;
    public delegate* unmanaged<nint, ulong, NativeValue*, byte*, byte> CanExecute;
    public delegate* unmanaged<nint, ulong, NativeValue*, byte> Execute;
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
    public delegate* unmanaged<nint, void> DispatchPosted;
    public delegate* unmanaged<nint, ulong, void> WindowClosed;
    public delegate* unmanaged<nint, void> DiagnosticsAvailable;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeWindowOptions
{
    public uint Size;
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
internal struct NativeDiagnosticContext
{
    public NativeBytes Key;
    public NativeBytes Value;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeDiagnostic
{
    public uint Code;
    public uint Severity;
    public ulong Document;
    public ulong Node;
    public NativeBytes Message;
    public NativeDiagnosticContext* Context;
    public nuint ContextLength;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeDiagnosticArray
{
    public NativeDiagnostic* Data;
    public nuint Length;
}