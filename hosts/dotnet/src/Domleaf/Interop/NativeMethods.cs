using Domleaf.Windowing;
using Domleaf.Dom;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

[assembly: DisableRuntimeMarshalling]

namespace Domleaf.Interop;

internal static unsafe partial class NativeMethods
{
    internal const string Library = "Domleaf";

    [LibraryImport(Library, EntryPoint = "domleaf_abi_version")]
    internal static partial uint AbiVersion();

    [LibraryImport(Library, EntryPoint = "domleaf_last_error_message")]
    internal static partial NativeBytes LastErrorMessage();

    [LibraryImport(Library, EntryPoint = "domleaf_last_native_error")]
    internal static partial byte LastNativeError(long* code);

    [LibraryImport(Library, EntryPoint = "domleaf_bytes_free")]
    internal static partial void FreeBytes(NativeBytes bytes);

    [LibraryImport(Library, EntryPoint = "domleaf_new")]
    internal static partial uint New(NativeHostCallbacks* callbacks, nint* output);

    [LibraryImport(Library, EntryPoint = "domleaf_free")]
    internal static partial uint Free(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_window_open")]
    internal static partial uint OpenWindow(
        nint engine,
        NativeStringView uri,
        ulong root,
        NativeWindowOptions* options,
        ulong* output);

    [LibraryImport(Library, EntryPoint = "domleaf_window_set_title")]
    internal static partial uint SetWindowTitle(nint engine, ulong id, NativeStringView title);
    [LibraryImport(Library, EntryPoint = "domleaf_window_resize")]
    internal static partial uint ResizeWindow(
        nint engine,
        ulong id,
        double width,
        double height);
    [LibraryImport(Library, EntryPoint = "domleaf_window_set_state")]
    internal static partial uint SetWindowState(nint engine, ulong id, uint state);

    [LibraryImport(Library, EntryPoint = "domleaf_window_request_close")]
    internal static partial uint RequestClose(
        nint engine,
        ulong window,
        NativeCompletion callbacks,
        ulong* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_request_exit")]
    internal static partial uint RequestExit(nint engine, NativeCompletion callbacks, ulong* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_window_vote")]
    internal static partial uint Vote(
        nint engine,
        ulong window,
        ulong ticket,
        byte allow);

    [LibraryImport(Library, EntryPoint = "domleaf_run")]
    internal static partial uint Run(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_quit")]
    internal static partial uint Quit(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_model_changed")]
    internal static partial uint ModelChanged(nint engine, ulong target, NativeStringView property);

    [LibraryImport(Library, EntryPoint = "domleaf_wake")]
    internal static partial uint Wake(nint engine);

    [LibraryImport(Library, EntryPoint = "domleaf_nodes_free")]
    internal static partial void FreeNodes(NativeNodes nodes);

    [LibraryImport(Library, EntryPoint = "domleaf_window_update_dom")]
    internal static partial uint UpdateDom(
        nint engine,
        ulong window,
        NativeCompletion completion,
        ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_query")]
    internal static partial uint DomQuery(
        nint document,
        ulong root,
        NativeStringView selector,
        byte firstOnly,
        NativeNodes* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_parent")]
    internal static partial uint DomParent(nint document, ulong node, ulong* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_children")]
    internal static partial uint DomChildren(nint document, ulong node, NativeNodes* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_tag")]
    internal static partial uint DomTag(nint document, ulong node, NativeBytes* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_get_text")]
    internal static partial uint DomGetText(nint document, ulong node, NativeBytes* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_set_text")]
    internal static partial uint DomSetText(nint document, ulong node, NativeStringView text);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_get_attribute")]
    internal static partial uint DomGetAttribute(
        nint document,
        ulong node,
        NativeStringView name,
        NativeBytes* output,
        byte* found);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_set_attribute")]
    internal static partial uint DomSetAttribute(
        nint document,
        ulong node,
        NativeStringView name,
        NativeStringView value);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_remove_attribute")]
    internal static partial uint DomRemoveAttribute(nint document, ulong node, NativeStringView name);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_create_element")]
    internal static partial uint DomCreateElement(nint document, NativeStringView name, ulong* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_create_text")]
    internal static partial uint DomCreateText(nint document, NativeStringView text, ulong* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_insert")]
    internal static partial uint DomInsert(
        nint document,
        ulong parent,
        ulong child,
        ulong before);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_remove")]
    internal static partial uint DomRemove(nint document, ulong node);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_focus")]
    internal static partial uint DomFocus(nint document, ulong node);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_rect")]
    internal static partial uint DomRect(nint document, ulong node, NativeRect* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_scroll_position")]
    internal static partial uint DomScrollPosition(nint document, ulong node, NativePoint* output);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_scroll_to")]
    internal static partial uint DomScrollTo(
        nint document,
        ulong node,
        double x,
        double y);

    [LibraryImport(Library, EntryPoint = "domleaf_dom_scroll_into_view")]
    internal static partial uint DomScrollIntoView(nint document, ulong node);
}