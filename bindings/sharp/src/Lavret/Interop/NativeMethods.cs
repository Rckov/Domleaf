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
    internal static partial uint Free(nint core);

    [LibraryImport(Library, EntryPoint = "engine_resource_register")]
    internal static partial uint RegisterResource(nint core, NativeResourceSource source, ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_document_create")]
    internal static partial uint CreateDocument(
        nint core,
        NativeDocumentSource source,
        NativeViewport viewport,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_document_destroy")]
    internal static partial uint DestroyDocument(nint core, ulong document);

    [LibraryImport(Library, EntryPoint = "engine_document_root")]
    internal static partial uint DocumentRoot(nint core, ulong document, ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_node_snapshot")]
    internal static partial uint SnapshotNode(
        nint core,
        ulong document,
        ulong node,
        NativeNodeSnapshot* output);

    [LibraryImport(Library, EntryPoint = "engine_node_snapshot_free")]
    internal static partial void FreeNodeSnapshot(NativeNodeSnapshot snapshot);

    [LibraryImport(Library, EntryPoint = "engine_handles_free")]
    internal static partial void FreeHandles(NativeHandleArray handles);

    [LibraryImport(Library, EntryPoint = "engine_node_create_element")]
    internal static partial uint CreateElement(nint core, ulong document, NativeStringView name, ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_node_create_text")]
    internal static partial uint CreateText(nint core, ulong document, NativeStringView text, ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_node_append")]
    internal static partial uint AppendNode(nint core, ulong document, ulong parent, ulong child);

    [LibraryImport(Library, EntryPoint = "engine_node_insert_before")]
    internal static partial uint InsertBefore(nint core, ulong document, ulong anchor, ulong node);

    [LibraryImport(Library, EntryPoint = "engine_node_move")]
    internal static partial uint MoveNode(nint core, ulong document, ulong node, ulong parent, ulong before);

    [LibraryImport(Library, EntryPoint = "engine_node_remove")]
    internal static partial uint RemoveNode(nint core, ulong document, ulong node);

    [LibraryImport(Library, EntryPoint = "engine_node_set_attribute")]
    internal static partial uint SetAttribute(
        nint core,
        ulong document,
        ulong node,
        NativeStringView name,
        NativeStringView value);

    [LibraryImport(Library, EntryPoint = "engine_node_remove_attribute")]
    internal static partial uint RemoveAttribute(nint core, ulong document, ulong node, NativeStringView name);

    [LibraryImport(Library, EntryPoint = "engine_node_replace_text")]
    internal static partial uint ReplaceText(nint core, ulong document, ulong node, NativeStringView text);

    [LibraryImport(Library, EntryPoint = "engine_document_set_viewport")]
    internal static partial uint SetViewport(nint core, ulong document, NativeViewport viewport);

    [LibraryImport(Library, EntryPoint = "engine_document_resolve")]
    internal static partial uint ResolveDocument(nint core, ulong document, ulong animationTimeNanoseconds);

    [LibraryImport(Library, EntryPoint = "engine_node_border_box")]
    internal static partial uint BorderBox(nint core, ulong document, ulong node, NativeRect* output);

    [LibraryImport(Library, EntryPoint = "engine_node_scrollport")]
    internal static partial uint Scrollport(nint core, ulong document, ulong node, NativeRect* output);

    [LibraryImport(Library, EntryPoint = "engine_document_hit_test")]
    internal static partial uint HitTest(
        nint core,
        ulong document,
        NativePoint point,
        NativeHandleArray* output);

    [LibraryImport(Library, EntryPoint = "engine_surface_create_win32")]
    internal static partial uint CreateWin32Surface(
        nint core,
        nint window,
        uint width,
        uint height,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "engine_surface_resize")]
    internal static partial uint ResizeSurface(nint core, ulong surface, uint width, uint height);

    [LibraryImport(Library, EntryPoint = "engine_surface_destroy")]
    internal static partial uint DestroySurface(nint core, ulong surface);

    [LibraryImport(Library, EntryPoint = "engine_surface_render")]
    internal static partial uint RenderSurface(
        nint core,
        ulong document,
        ulong surface,
        NativeRenderResult* output);

    [LibraryImport(Library, EntryPoint = "engine_input_dispatch")]
    internal static partial uint DispatchInput(nint core, ulong document, NativeInputEvent input);

    [LibraryImport(Library, EntryPoint = "engine_ui_events_drain")]
    internal static partial uint DrainUiEvents(nint core, NativeUiEventArray* output);

    [LibraryImport(Library, EntryPoint = "engine_ui_events_free")]
    internal static partial void FreeUiEvents(NativeUiEventArray events);

    [LibraryImport(Library, EntryPoint = "engine_diagnostics_drain")]
    internal static partial uint DrainDiagnostics(nint core, NativeDiagnosticArray* output);

    [LibraryImport(Library, EntryPoint = "engine_diagnostics_free")]
    internal static partial void FreeDiagnostics(NativeDiagnosticArray diagnostics);
}
