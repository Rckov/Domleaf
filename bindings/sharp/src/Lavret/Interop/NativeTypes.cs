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

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeResourceSource
{
    public NativeStringView Uri;
    public NativeStringView MediaType;
    public uint Kind;
    public byte* Data;
    public nuint Length;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeNodeAttribute
{
    public NativeBytes Name;
    public NativeBytes Value;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeNodeSnapshot
{
    public uint Kind;
    public NativeBytes Name;
    public NativeBytes Text;
    public NativeNodeAttribute* Attributes;
    public nuint AttributesLength;
    public NativeHandleArray Children;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeHandleArray
{
    public ulong* Data;
    public nuint Length;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRenderResult
{
    public uint Width;
    public uint Height;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeInputEvent
{
    public uint Kind;
    public ulong PointerId;
    public uint PointerKind;
    public byte IsPrimary;
    public NativePoint Position;
    public uint Button;
    public uint Buttons;
    public uint Modifiers;
    public double DeltaX;
    public double DeltaY;
    public uint KeyKind;
    public uint NamedKey;
    public NativeStringView KeyText;
    public NativeStringView PhysicalKey;
    public uint KeyLocation;
    public byte Repeat;
    public NativeStringView Text;
    public byte HasImeSelection;
    public nuint ImeSelectionStart;
    public nuint ImeSelectionEnd;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativePoint
{
    public double X;
    public double Y;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRect
{
    public double X;
    public double Y;
    public double Width;
    public double Height;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeUiEvent
{
    public ulong Target;
    public uint Kind;
    public uint DataKind;
    public NativeBytes Text;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeUiEventArray
{
    public NativeUiEvent* Data;
    public nuint Length;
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

internal sealed record NodeSnapshot(
    uint Kind,
    string Name,
    string Text,
    IReadOnlyList<KeyValuePair<string, string>> Attributes,
    IReadOnlyList<ulong> Children);

internal readonly record struct UiEvent(ulong Target, uint Kind, string? Text);
