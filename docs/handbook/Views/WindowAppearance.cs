using System.Runtime.InteropServices;

namespace Domleaf.Handbook.Views;

internal static partial class WindowAppearance
{
    private const uint GetClientAreaAnimation = 0x1042;

    internal static bool ReducedMotion =>
        SystemParametersInfoW(GetClientAreaAnimation, 0, out int enabled, 0) != 0 && enabled == 0;

    [LibraryImport("user32.dll")]
    private static partial int SystemParametersInfoW(uint action, uint parameter, out int value, uint flags);
}