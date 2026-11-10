using System.Diagnostics;
using System.Runtime.CompilerServices;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Lavret.Hosting;
using Lavret.Interop;
using Lavret.Windowing;

namespace Lavret.Platforms.Windows;

internal sealed unsafe class WindowsWindow(View view) : IDisposable
{
    internal const uint DispatchMessage = WindowsNative.WmApp + 1;
    private const uint AnimationFrameMessage = WindowsNative.WmApp + 2;
    private const int AnimationFrameMilliseconds = 16;
    private const int AnimationDurationMilliseconds = 500;

    private readonly Stopwatch _clock = Stopwatch.StartNew();
    private GCHandle _self;
    private ulong _surface;
    private double _scale = 1;
    private ExceptionDispatchInfo? _failure;
    private char _highSurrogate;
    private WindowOptions _options = new();
    private WindowDispatcher? _dispatcher;
    private Timer? _closeTimer;
    private Timer? _animationTimer;
    private long _animateUntil;
    private bool _animationScheduled;
    private nint _icon;
    private nint _smallIcon;

    public nint Handle { get; private set; }

    public int ShowCommand => _options.StartMaximized ? WindowsNative.SwMaximize : WindowsNative.SwShow;

    public void Create(nint instance, string className, WindowOptions options)
    {
        _options = options;
        _self = GCHandle.Alloc(this);
        uint style = WindowStyle(options);
        Rect frame = new() { Right = options.Width, Bottom = options.Height };
        WindowsNative.AdjustWindowRectForDpi(
            &frame,
            style,
            false,
            0,
            96);
        Handle = WindowsNative.CreateWindow(
            0,
            className,
            options.Title,
            style,
            WindowsNative.CwUseDefault,
            WindowsNative.CwUseDefault,
            frame.Right - frame.Left,
            frame.Bottom - frame.Top,
            0,
            0,
            instance,
            GCHandle.ToIntPtr(_self));
        if (Handle == 0)
        {
            _self.Free();
            throw new InvalidOperationException("The window could not be created.");
        }

        Rect client = default;
        WindowsNative.GetClientRect(Handle, &client);
        uint width = (uint)Math.Max(1, client.Right - client.Left);
        uint height = (uint)Math.Max(1, client.Bottom - client.Top);
        _scale = Math.Max(1, WindowsNative.GetDpiForWindow(Handle)) / 96d;
        _surface = view.CreateSurface(Handle, width, height);
        _dispatcher = new WindowDispatcher(Handle, Environment.CurrentManagedThreadId);
        view.Dispatcher = _dispatcher;
        view.WindowAction += WindowAction;
        view.Invalidated += Invalidate;
        view.Resize(_surface, (int)width, (int)height, _scale);
        ApplyIcon(options.IconPath);
        StartAnimation();
        if (options.CloseAfterMilliseconds > 0)
        {
            _closeTimer = new Timer(
                _ => WindowsNative.PostMessage(Handle, WindowsNative.WmClose, 0, 0),
                null,
                options.CloseAfterMilliseconds,
                Timeout.Infinite);
        }
    }

    public void ThrowFailure() => _failure?.Throw();

    public void Dispose()
    {
        if (Handle != 0)
        {
            WindowsNative.DestroyWindow(Handle);
        }

        if (_self.IsAllocated)
        {
            _self.Free();
        }
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    internal static nint WindowProcedure(nint window, uint message, nuint wParam, nint lParam)
    {
        if (message == WindowsNative.WmNcCreate)
        {
            CreateStruct* create = (CreateStruct*)lParam;
            WindowsNative.SetWindowLongPtr(window, WindowsNative.GwlpUserData, create->CreateParams);
        }

        nint stored = WindowsNative.GetWindowLongPtr(window, WindowsNative.GwlpUserData);
        if (stored == 0)
        {
            return WindowsNative.DefWindowProc(window, message, wParam, lParam);
        }

        WindowsWindow owner = (WindowsWindow)GCHandle.FromIntPtr(stored).Target!;
        try
        {
            return owner.Process(window, message, wParam, lParam);
        }
        catch (Exception exception)
        {
            owner._failure = ExceptionDispatchInfo.Capture(exception);
            WindowsNative.DestroyWindow(window);
            return 0;
        }
    }

    private nint Process(nint window, uint message, nuint wParam, nint lParam)
    {
        switch (message)
        {
            case WindowsNative.WmClose:
                WindowsNative.DestroyWindow(window);
                return 0;
            case DispatchMessage:
                _dispatcher?.RunPending();
                return 0;
            case AnimationFrameMessage:
                AdvanceAnimation();
                return 0;
            case WindowsNative.WmGetMinMaxInfo:
                ApplyMinimumSize(lParam);
                return 0;
            case WindowsNative.WmNcHitTest:
                return HitTestWindow(window, lParam);
            case WindowsNative.WmDestroy:
                DestroySurface();
                WindowsNative.PostQuitMessage(0);
                return 0;
            case WindowsNative.WmPaint:
                Paint(window);
                return 0;
            case WindowsNative.WmSize:
                Resize();
                return 0;
            case WindowsNative.WmSetFocus:
                DispatchSimple(12);
                return 0;
            case WindowsNative.WmKillFocus:
                DispatchSimple(13);
                return 0;
            case WindowsNative.WmMouseMove:
                DispatchPointer(0, wParam, lParam, 0);
                return 0;
            case WindowsNative.WmLButtonDown:
                WindowsNative.SetCapture(window);
                DispatchPointer(1, wParam, lParam, 0);
                return 0;
            case WindowsNative.WmLButtonUp:
                DispatchPointer(2, wParam, lParam, 0);
                WindowsNative.ReleaseCapture();
                return 0;
            case WindowsNative.WmRButtonDown:
                WindowsNative.SetCapture(window);
                DispatchPointer(1, wParam, lParam, 1);
                return 0;
            case WindowsNative.WmRButtonUp:
                DispatchPointer(2, wParam, lParam, 1);
                WindowsNative.ReleaseCapture();
                return 0;
            case WindowsNative.WmMButtonDown:
                WindowsNative.SetCapture(window);
                DispatchPointer(1, wParam, lParam, 2);
                return 0;
            case WindowsNative.WmMButtonUp:
                DispatchPointer(2, wParam, lParam, 2);
                WindowsNative.ReleaseCapture();
                return 0;
            case WindowsNative.WmMouseWheel:
                DispatchWheel(wParam, lParam);
                return 0;
            case WindowsNative.WmKeyDown:
                DispatchKey(6, wParam, lParam);
                return 0;
            case WindowsNative.WmKeyUp:
                DispatchKey(7, wParam, lParam);
                return 0;
            case WindowsNative.WmChar:
                DispatchText((char)wParam);
                return 0;
            default:
                return WindowsNative.DefWindowProc(window, message, wParam, lParam);
        }
    }

    private void Paint(nint window)
    {
        PaintStruct paint = default;
        WindowsNative.BeginPaint(window, &paint);
        try
        {
            if (_surface != 0)
            {
                view.Render(_surface, _clock.Elapsed);
            }
        }
        finally
        {
            WindowsNative.EndPaint(window, &paint);
        }
    }

    private void Resize()
    {
        if (_surface == 0)
        {
            return;
        }

        Rect client = default;
        WindowsNative.GetClientRect(Handle, &client);
        int width = client.Right - client.Left;
        int height = client.Bottom - client.Top;
        if (width <= 0 || height <= 0)
        {
            return;
        }

        _scale = Math.Max(1, WindowsNative.GetDpiForWindow(Handle)) / 96d;
        view.Resize(_surface, width, height, _scale);
    }

    private void DispatchSimple(uint kind)
    {
        NativeInputEvent input = new() { Kind = kind };
        Dispatch(input);
    }

    private void DispatchPointer(uint kind, nuint wParam, nint lParam, uint button)
    {
        NativeInputEvent input = new()
        {
            Kind = kind,
            PointerId = 1,
            PointerKind = 0,
            IsPrimary = 1,
            Position = Position(lParam),
            Button = button,
            Buttons = Buttons(wParam),
            Modifiers = Modifiers(wParam),
        };
        Dispatch(input);
    }

    private void DispatchWheel(nuint wParam, nint lParam)
    {
        Point point = new()
        {
            X = SignedLow(lParam),
            Y = SignedHigh(lParam),
        };
        WindowsNative.ScreenToClient(Handle, &point);
        short delta = unchecked((short)((wParam >> 16) & 0xffff));
        NativeInputEvent input = new()
        {
            Kind = 5,
            PointerId = 1,
            PointerKind = 0,
            IsPrimary = 1,
            Position = new NativePoint { X = point.X / _scale, Y = point.Y / _scale },
            Buttons = Buttons(wParam),
            Modifiers = Modifiers(wParam),
            DeltaY = delta / 120d * 48d,
        };
        Dispatch(input);
    }

    private void DispatchKey(uint kind, nuint wParam, nint lParam)
    {
        uint named = NamedKey((uint)wParam);
        NativeInputEvent input = new()
        {
            Kind = kind,
            KeyKind = named == uint.MaxValue ? 0u : 1u,
            NamedKey = named == uint.MaxValue ? 0u : named,
            Modifiers = KeyboardModifiers(),
            Repeat = (byte)(((lParam >> 30) & 1) != 0 ? 1 : 0),
        };
        Dispatch(input);
    }

    private void DispatchText(char value)
    {
        if (char.IsControl(value))
        {
            _highSurrogate = '\0';
            return;
        }

        if (char.IsHighSurrogate(value))
        {
            _highSurrogate = value;
            return;
        }

        string text = _highSurrogate != 0 && char.IsLowSurrogate(value)
            ? new string([_highSurrogate, value])
            : value.ToString();
        _highSurrogate = '\0';
        using Utf8String content = new(text);
        NativeInputEvent input = new()
        {
            Kind = 8,
            Text = content.View,
        };
        Dispatch(input);
    }

    private void Dispatch(NativeInputEvent input)
    {
        view.Dispatch(input, _clock.Elapsed);
        StartAnimation();
    }

    private void StartAnimation()
    {
        _animateUntil = _clock.ElapsedMilliseconds + AnimationDurationMilliseconds;
        _animationTimer ??= new Timer(
            _ => WindowsNative.PostMessage(Handle, AnimationFrameMessage, 0, 0));
        if (_animationScheduled)
        {
            return;
        }

        _animationScheduled = true;
        _animationTimer.Change(AnimationFrameMilliseconds, Timeout.Infinite);
    }

    private void AdvanceAnimation()
    {
        view.AdvanceAnimations(_clock.Elapsed);
        if (_clock.ElapsedMilliseconds < _animateUntil)
        {
            _animationTimer?.Change(AnimationFrameMilliseconds, Timeout.Infinite);
            return;
        }

        _animationScheduled = false;
    }

    private NativePoint Position(nint lParam) => new()
    {
        X = SignedLow(lParam) / _scale,
        Y = SignedHigh(lParam) / _scale,
    };

    private uint Buttons(nuint value)
    {
        uint buttons = 0;
        if ((value & 0x0001) != 0) buttons |= 1;
        if ((value & 0x0002) != 0) buttons |= 2;
        if ((value & 0x0010) != 0) buttons |= 4;
        return buttons;
    }

    private uint Modifiers(nuint value)
    {
        uint modifiers = 0;
        if ((value & 0x0004) != 0) modifiers |= 1;
        if ((value & 0x0008) != 0) modifiers |= 2;
        return modifiers;
    }

    private uint KeyboardModifiers()
    {
        uint modifiers = 0;
        if (WindowsNative.GetKeyState(0x10) < 0) modifiers |= 1;
        if (WindowsNative.GetKeyState(0x11) < 0) modifiers |= 2;
        if (WindowsNative.GetKeyState(0x12) < 0) modifiers |= 4;
        if (WindowsNative.GetKeyState(0x5B) < 0 || WindowsNative.GetKeyState(0x5C) < 0) modifiers |= 8;
        return modifiers;
    }

    private uint NamedKey(uint key) => key switch
    {
        0x12 => 0,
        0x28 => 1,
        0x25 => 2,
        0x27 => 3,
        0x26 => 4,
        0x08 => 5,
        0x11 => 6,
        0x2E => 7,
        0x23 => 8,
        0x0D => 9,
        0x1B => 10,
        0x24 => 11,
        0x2D => 12,
        0x5B or 0x5C => 13,
        0x22 => 14,
        0x21 => 15,
        0x10 => 16,
        0x20 => 17,
        0x09 => 18,
        _ => uint.MaxValue,
    };

    private void Invalidate()
    {
        if (Handle != 0)
        {
            WindowsNative.InvalidateRect(Handle, null, false);
        }
    }

    private void DestroySurface()
    {
        _animationTimer?.Dispose();
        _animationTimer = null;
        _animationScheduled = false;
        _closeTimer?.Dispose();
        _closeTimer = null;
        view.WindowAction -= WindowAction;
        view.Invalidated -= Invalidate;
        view.Dispatcher = null;
        _dispatcher = null;
        if (_surface != 0)
        {
            view.DestroySurface(_surface);
            _surface = 0;
        }

        Handle = 0;
        if (_smallIcon != 0)
        {
            WindowsNative.DestroyIcon(_smallIcon);
            _smallIcon = 0;
        }

        if (_icon != 0)
        {
            WindowsNative.DestroyIcon(_icon);
            _icon = 0;
        }
    }

    private static uint WindowStyle(WindowOptions options)
    {
        if (options.Chrome == WindowChrome.Native)
        {
            return options.Resizable
                ? WindowsNative.WsOverlappedWindow
                : WindowsNative.WsOverlappedWindow & ~WindowsNative.WsThickFrame & ~WindowsNative.WsMaximizeBox;
        }

        uint style = WindowsNative.WsPopup | WindowsNative.WsSysMenu | WindowsNative.WsMinimizeBox;
        if (options.Resizable)
        {
            style |= WindowsNative.WsThickFrame | WindowsNative.WsMaximizeBox;
        }

        return style;
    }

    private nint HitTestWindow(nint window, nint lParam)
    {
        nint system = WindowsNative.DefWindowProc(window, WindowsNative.WmNcHitTest, 0, lParam);
        if (_options.Chrome != WindowChrome.Custom || system != 1)
        {
            return system;
        }

        if (!view.IsResolved)
        {
            return 1;
        }

        Point point = new() { X = SignedLow(lParam), Y = SignedHigh(lParam) };
        WindowsNative.ScreenToClient(window, &point);
        return view.IsWindowDragRegion(point.X / _scale, point.Y / _scale) ? 2 : 1;
    }

    private void ApplyMinimumSize(nint lParam)
    {
        MinMaxInfo* limits = (MinMaxInfo*)lParam;
        if (_options.MinWidth > 0)
        {
            limits->MinTrackSize.X = (int)Math.Ceiling(_options.MinWidth * _scale);
        }

        if (_options.MinHeight > 0)
        {
            limits->MinTrackSize.Y = (int)Math.Ceiling(_options.MinHeight * _scale);
        }
    }

    private void WindowAction(string action)
    {
        switch (action)
        {
            case "minimize":
                WindowsNative.ShowWindow(Handle, WindowsNative.SwMinimize);
                break;
            case "maximize":
                WindowsNative.ShowWindow(
                    Handle,
                    WindowsNative.IsZoomed(Handle) ? WindowsNative.SwRestore : WindowsNative.SwMaximize);
                break;
            case "close":
                WindowsNative.PostMessage(Handle, WindowsNative.WmClose, 0, 0);
                break;
        }
    }

    private void ApplyIcon(string? path)
    {
        if (path is null || !File.Exists(path))
        {
            return;
        }

        _smallIcon = WindowsNative.LoadImage(0, path, WindowsNative.ImageIcon, 16, 16, WindowsNative.LrLoadFromFile);
        _icon = WindowsNative.LoadImage(0, path, WindowsNative.ImageIcon, 32, 32, WindowsNative.LrLoadFromFile);
        if (_smallIcon != 0)
        {
            WindowsNative.SendMessage(Handle, WindowsNative.WmSetIcon, WindowsNative.IconSmall, _smallIcon);
        }

        if (_icon != 0)
        {
            WindowsNative.SendMessage(Handle, WindowsNative.WmSetIcon, WindowsNative.IconBig, _icon);
        }
    }

    private int SignedLow(nint value) => unchecked((short)((long)value & 0xffff));

    private int SignedHigh(nint value) => unchecked((short)(((long)value >> 16) & 0xffff));
}
