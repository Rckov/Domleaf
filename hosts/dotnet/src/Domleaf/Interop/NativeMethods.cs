using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

[assembly: DisableRuntimeMarshalling]

namespace Domleaf.Interop;

internal static unsafe partial class NativeMethods
{
    internal const string Library = "domleafnative";

    [LibraryImport(Library, EntryPoint = "domleaf_abi_version")]
    internal static partial uint AbiVersion();

    [LibraryImport(Library, EntryPoint = "domleaf_last_error_message")]
    internal static partial NativeBytes LastErrorMessage();

    [LibraryImport(Library, EntryPoint = "domleaf_bytes_free")]
    internal static partial void FreeBytes(NativeBytes bytes);

    [LibraryImport(Library, EntryPoint = "domleaf_new")]
    internal static partial uint New(NativeHostCallbacks* callbacks, nint* output);

    [LibraryImport(Library, EntryPoint = "domleaf_free")]
    internal static partial uint Free(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_window_open")]
    internal static partial uint OpenWindow(
        nint engine,
        NativeStringView html,
        NativeStringView uri,
        ulong root,
        NativeWindowOptions* options,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "domleaf_window_close")]
    internal static partial uint CloseWindow(nint engine, ulong window);

    [LibraryImport(Library, EntryPoint = "domleaf_run")]
    internal static partial uint Run(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_quit")]
    internal static partial uint Quit(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_model_changed")]
    internal static partial uint ModelChanged(nint engine, ulong target, NativeStringView property);

    [LibraryImport(Library, EntryPoint = "domleaf_wake")]
    internal static partial uint Wake(nint engine);
}