using System.Runtime.InteropServices;
using Domleaf.Desktop;

namespace Domleaf.Interop;

[StructLayout(LayoutKind.Sequential)]
internal struct NativePreferences
{
    internal PlatformTheme Theme;
    internal uint Motion;
    internal readonly PlatformPreferencesSnapshot Snapshot()
    {
        return new(Theme, Motion switch
        {
            1 => false,
            2 => true,
            _ => null
        });
    }
}
internal static unsafe partial class NativeMethods
{
    [LibraryImport(Library, EntryPoint = "domleaf_preferences_current")]
    internal static partial uint PreferencesCurrent(nint engine, NativePreferences* output);
    [LibraryImport(Library, EntryPoint = "domleaf_preferences_listen")]
    internal static partial uint PreferencesListen(nint engine, nint context, delegate* unmanaged<nint, NativePreferences, void> changed);
}
internal unsafe partial class NativeCore
{
    internal PlatformPreferencesSnapshot CurrentPreferences()
    {
        NativePreferences value = default;
        Check(NativeMethods.PreferencesCurrent(_handle, &value));
        return value.Snapshot();
    }
    internal void WatchPreferences(nint context, bool watch)
    {
        Check(NativeMethods.PreferencesListen(_handle, context, watch ? &HostCallbacks.PreferencesChanged : null));
    }
}
