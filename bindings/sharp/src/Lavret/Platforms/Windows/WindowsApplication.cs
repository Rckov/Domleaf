using Lavret.Hosting;
using Lavret.Windowing;

namespace Lavret.Platforms.Windows;

internal sealed unsafe class WindowsApplication
{
    private const string WindowClassName = "Lavret.Window";

    private readonly nint _instance = WindowsNative.GetModuleHandle(null);

    public WindowsApplication()
    {
        fixed (char* className = WindowClassName)
        {
            WindowClass windowClass = new()
            {
                Size = (uint)sizeof(WindowClass),
                Style = WindowsNative.CsDoubleClicks,
                WindowProcedure = &WindowsWindow.WindowProcedure,
                Instance = _instance,
                Cursor = WindowsNative.LoadCursor(0, (nint)WindowsNative.IdcArrow),
                ClassName = className,
            };
            if (WindowsNative.RegisterClass(&windowClass) == 0)
            {
                throw new InvalidOperationException("The window class could not be registered.");
            }
        }
    }

    public int Run(View view, WindowOptions options)
    {
        try
        {
            using WindowsWindow window = new(view);
            window.Create(_instance, WindowClassName, options);
            WindowsNative.ShowWindow(window.Handle, window.ShowCommand);
            WindowsNative.UpdateWindow(window.Handle);

            Message message = default;
            int result;
            while ((result = WindowsNative.GetMessage(&message, 0, 0, 0)) > 0)
            {
                WindowsNative.TranslateMessage(&message);
                WindowsNative.DispatchMessage(&message);
            }

            window.ThrowFailure();
            if (result < 0)
            {
                throw new InvalidOperationException("The Windows message loop failed.");
            }

            return (int)message.WParam;
        }
        finally
        {
            WindowsNative.UnregisterClass(WindowClassName, _instance);
        }
    }
}