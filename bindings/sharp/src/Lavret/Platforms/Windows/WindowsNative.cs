using System.Runtime.InteropServices;

namespace Lavret.Platforms.Windows;

internal static unsafe partial class WindowsNative
{
    internal const uint WmCreate = 0x0001;
    internal const uint WmDestroy = 0x0002;
    internal const uint WmSize = 0x0005;
    internal const uint WmSetFocus = 0x0007;
    internal const uint WmKillFocus = 0x0008;
    internal const uint WmPaint = 0x000F;
    internal const uint WmClose = 0x0010;
    internal const uint WmGetMinMaxInfo = 0x0024;
    internal const uint WmNcHitTest = 0x0084;
    internal const uint WmNcCreate = 0x0081;
    internal const uint WmKeyDown = 0x0100;
    internal const uint WmKeyUp = 0x0101;
    internal const uint WmChar = 0x0102;
    internal const uint WmMouseMove = 0x0200;
    internal const uint WmLButtonDown = 0x0201;
    internal const uint WmLButtonUp = 0x0202;
    internal const uint WmRButtonDown = 0x0204;
    internal const uint WmRButtonUp = 0x0205;
    internal const uint WmMButtonDown = 0x0207;
    internal const uint WmMButtonUp = 0x0208;
    internal const uint WmMouseWheel = 0x020A;
    internal const uint WmApp = 0x8000;
    internal const uint CsDoubleClicks = 0x0008;
    internal const uint WsOverlappedWindow = 0x00CF0000;
    internal const uint WsPopup = 0x80000000;
    internal const uint WsThickFrame = 0x00040000;
    internal const uint WsMinimizeBox = 0x00020000;
    internal const uint WsMaximizeBox = 0x00010000;
    internal const uint WsSysMenu = 0x00080000;
    internal const int CwUseDefault = unchecked((int)0x80000000);
    internal const int SwShow = 5;
    internal const int SwMinimize = 6;
    internal const int SwMaximize = 3;
    internal const int SwRestore = 9;
    internal const int GwlpUserData = -21;
    internal const uint IdcArrow = 32512;
    internal const uint ImageIcon = 1;
    internal const uint LrLoadFromFile = 0x0010;
    internal const uint WmSetIcon = 0x0080;
    internal const int IconSmall = 0;
    internal const int IconBig = 1;

    [LibraryImport("kernel32", EntryPoint = "GetModuleHandleW", StringMarshalling = StringMarshalling.Utf16)]
    internal static partial nint GetModuleHandle(string? moduleName);

    [LibraryImport("user32", EntryPoint = "RegisterClassExW")]
    internal static partial ushort RegisterClass(WindowClass* windowClass);

    [LibraryImport("user32", EntryPoint = "UnregisterClassW", StringMarshalling = StringMarshalling.Utf16)]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool UnregisterClass(string className, nint instance);

    [LibraryImport("user32", EntryPoint = "CreateWindowExW", StringMarshalling = StringMarshalling.Utf16)]
    internal static partial nint CreateWindow(
        uint extendedStyle,
        string className,
        string title,
        uint style,
        int x,
        int y,
        int width,
        int height,
        nint parent,
        nint menu,
        nint instance,
        nint parameters);

    [LibraryImport("user32", EntryPoint = "DefWindowProcW")]
    internal static partial nint DefWindowProc(nint window, uint message, nuint wParam, nint lParam);

    [LibraryImport("user32", EntryPoint = "GetMessageW")]
    internal static partial int GetMessage(Message* message, nint window, uint first, uint last);

    [LibraryImport("user32", EntryPoint = "TranslateMessage")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool TranslateMessage(Message* message);

    [LibraryImport("user32", EntryPoint = "DispatchMessageW")]
    internal static partial nint DispatchMessage(Message* message);

    [LibraryImport("user32", EntryPoint = "ShowWindow")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool ShowWindow(nint window, int command);

    [LibraryImport("user32", EntryPoint = "UpdateWindow")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool UpdateWindow(nint window);

    [LibraryImport("user32", EntryPoint = "PostMessageW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool PostMessage(nint window, uint message, nuint wParam, nint lParam);

    [LibraryImport("user32", EntryPoint = "SendMessageW")]
    internal static partial nint SendMessage(nint window, uint message, nuint wParam, nint lParam);

    [LibraryImport("user32", EntryPoint = "IsZoomed")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool IsZoomed(nint window);

    [LibraryImport("user32", EntryPoint = "DestroyWindow")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool DestroyWindow(nint window);

    [LibraryImport("user32", EntryPoint = "PostQuitMessage")]
    internal static partial void PostQuitMessage(int code);

    [LibraryImport("user32", EntryPoint = "SetWindowLongPtrW")]
    internal static partial nint SetWindowLongPtr(nint window, int index, nint value);

    [LibraryImport("user32", EntryPoint = "GetWindowLongPtrW")]
    internal static partial nint GetWindowLongPtr(nint window, int index);

    [LibraryImport("user32", EntryPoint = "GetClientRect")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool GetClientRect(nint window, Rect* rect);

    [LibraryImport("user32", EntryPoint = "BeginPaint")]
    internal static partial nint BeginPaint(nint window, PaintStruct* paint);

    [LibraryImport("user32", EntryPoint = "EndPaint")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool EndPaint(nint window, PaintStruct* paint);

    [LibraryImport("user32", EntryPoint = "InvalidateRect")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool InvalidateRect(nint window, Rect* rect, [MarshalAs(UnmanagedType.Bool)] bool erase);

    [LibraryImport("user32", EntryPoint = "GetDpiForWindow")]
    internal static partial uint GetDpiForWindow(nint window);

    [LibraryImport("user32", EntryPoint = "AdjustWindowRectExForDpi")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool AdjustWindowRectForDpi(
        Rect* rect,
        uint style,
        [MarshalAs(UnmanagedType.Bool)] bool menu,
        uint extendedStyle,
        uint dpi);

    [LibraryImport("user32", EntryPoint = "LoadCursorW")]
    internal static partial nint LoadCursor(nint instance, nint cursor);

    [LibraryImport("user32", EntryPoint = "SetCapture")]
    internal static partial nint SetCapture(nint window);

    [LibraryImport("user32", EntryPoint = "ReleaseCapture")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool ReleaseCapture();

    [LibraryImport("user32", EntryPoint = "ScreenToClient")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool ScreenToClient(nint window, Point* point);

    [LibraryImport("user32", EntryPoint = "GetKeyState")]
    internal static partial short GetKeyState(int virtualKey);

    [LibraryImport("user32", EntryPoint = "LoadImageW", StringMarshalling = StringMarshalling.Utf16)]
    internal static partial nint LoadImage(
        nint instance,
        string name,
        uint type,
        int width,
        int height,
        uint flags);

    [LibraryImport("user32", EntryPoint = "DestroyIcon")]
    [return: MarshalAs(UnmanagedType.Bool)]
    internal static partial bool DestroyIcon(nint icon);
}

[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
internal unsafe struct WindowClass
{
    public uint Size;
    public uint Style;
    public delegate* unmanaged[Stdcall]<nint, uint, nuint, nint, nint> WindowProcedure;
    public int ClassExtra;
    public int WindowExtra;
    public nint Instance;
    public nint Icon;
    public nint Cursor;
    public nint Background;
    public char* MenuName;
    public char* ClassName;
    public nint SmallIcon;
}

[StructLayout(LayoutKind.Sequential)]
internal struct Message
{
    public nint Window;
    public uint Id;
    public nuint WParam;
    public nint LParam;
    public uint Time;
    public Point Position;
    public uint Private;
}

[StructLayout(LayoutKind.Sequential)]
internal struct Point
{
    public int X;
    public int Y;
}

[StructLayout(LayoutKind.Sequential)]
internal struct Rect
{
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct PaintStruct
{
    public nint DeviceContext;
    public int Erase;
    public Rect Paint;
    public int Restore;
    public int IncUpdate;
    public fixed byte Reserved[32];
}

[StructLayout(LayoutKind.Sequential)]
internal struct CreateStruct
{
    public nint CreateParams;
    public nint Instance;
    public nint Menu;
    public nint Parent;
    public int Height;
    public int Width;
    public int Y;
    public int X;
    public int Style;
    public nint Name;
    public nint Class;
    public uint ExtendedStyle;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MinMaxInfo
{
    public Point Reserved;
    public Point MaxSize;
    public Point MaxPosition;
    public Point MinTrackSize;
    public Point MaxTrackSize;
}