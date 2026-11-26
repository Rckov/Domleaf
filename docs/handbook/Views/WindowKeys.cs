using System.ComponentModel;
using System.Runtime.InteropServices;

namespace Domleaf.Handbook.Views;

internal static class WindowKeys
{
    private const uint SystemCommand = 0x0112;
    private const nuint Minimize = 0xf020;
    private const nuint Maximize = 0xf030;
    private const nuint Close = 0xf060;
    private const nuint Restore = 0xf120;

    internal static void Activate(DomEvent e)
    {
        if (!Keyboard.Activate(e))
        {
            return;
        }

        nint window = GetActiveWindow();
        if (window == 0)
        {
            return;
        }

        nuint command = e.CurrentTarget?.GetAttribute("data-window-action") switch
        {
            "minimize" => Minimize,
            "maximize" => IsZoomed(window) != 0 ? Restore : Maximize,
            "close" => Close,
            _ => throw new InvalidOperationException("Unknown title bar action.")
        };
        if (PostMessageW(window, SystemCommand, command, 0) == 0)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
    }

    [DllImport("user32.dll")]
    private static extern nint GetActiveWindow();

    [DllImport("user32.dll")]
    private static extern int IsZoomed(nint window);

    [DllImport("user32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern int PostMessageW(nint window, uint message, nuint wParam, nint lParam);
}