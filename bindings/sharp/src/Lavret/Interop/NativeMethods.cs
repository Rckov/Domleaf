using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

[assembly: DisableRuntimeMarshalling]

namespace Lavret.Interop;

internal static unsafe partial class NativeMethods
{
    internal const string Library = "engine_native";

    [LibraryImport(Library, EntryPoint = "engine_abi_version")]
    internal static partial uint AbiVersion();

    [LibraryImport(Library, EntryPoint = "engine_last_error_message")]
    internal static partial NativeBytes LastErrorMessage();

    [LibraryImport(Library, EntryPoint = "engine_bytes_free")]
    internal static partial void FreeBytes(NativeBytes bytes);

    [LibraryImport(Library, EntryPoint = "engine_new")]
    internal static partial uint New(NativeOptions* options, nint* output);

    [LibraryImport(Library, EntryPoint = "engine_free")]
    internal static partial uint Free(nint engine);

    [LibraryImport(Library, EntryPoint = "engine_set_host_callbacks")]
    internal static partial uint SetHostCallbacks(nint engine, NativeHostCallbacks* callbacks);

    [LibraryImport(Library, EntryPoint = "engine_document_create")]
    internal static partial uint CreateDocument(
        nint engine,
        NativeDocumentSource source,
        NativeViewport viewport,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_document_destroy")]
    internal static partial uint DestroyDocument(nint engine, ulong document);

    [LibraryImport(Library, EntryPoint = "engine_document_bind")]
    internal static partial uint BindDocument(nint engine, ulong document, ulong root);

    [LibraryImport(Library, EntryPoint = "engine_model_changed")]
    internal static partial uint ModelChanged(nint engine, ulong target, NativeStringView property);

    [LibraryImport(Library, EntryPoint = "engine_wake")]
    internal static partial uint Wake(nint engine);

    [LibraryImport(Library, EntryPoint = "engine_window_create")]
    internal static partial uint CreateWindow(
        nint engine,
        ulong document,
        NativeWindowOptions* options,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_window_destroy")]
    internal static partial uint DestroyWindow(nint engine, ulong window);

    [LibraryImport(Library, EntryPoint = "engine_run")]
    internal static partial uint Run(nint engine);

    [LibraryImport(Library, EntryPoint = "engine_diagnostics_drain")]
    internal static partial uint DrainDiagnostics(nint engine, NativeDiagnosticArray* output);

    [LibraryImport(Library, EntryPoint = "engine_diagnostics_free")]
    internal static partial void FreeDiagnostics(NativeDiagnosticArray diagnostics);
}