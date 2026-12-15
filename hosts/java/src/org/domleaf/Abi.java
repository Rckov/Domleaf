package org.domleaf;

import java.lang.foreign.*;
import java.lang.invoke.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import java.util.NoSuchElementException;

final class Abi {
    static final AddressLayout P = ValueLayout.ADDRESS;
    static final ValueLayout.OfLong J = ValueLayout.JAVA_LONG;
    static final ValueLayout.OfByte B = ValueLayout.JAVA_BYTE;
    static final ValueLayout.OfInt U = ValueLayout.JAVA_INT;
    static final ValueLayout.OfDouble D = ValueLayout.JAVA_DOUBLE;
    static final MemorySegment NIL = MemorySegment.NULL;
    static final Linker LINK = Linker.nativeLinker();

    private static MemoryLayout pad(long bytes) {
        return MemoryLayout.paddingLayout(bytes);
    }

    static final StructLayout BYTES =
            MemoryLayout.structLayout(P.withName("data"), J.withName("length"));
    static final StructLayout STRINGVIEW =
            MemoryLayout.structLayout(P.withName("data"), J.withName("length"));
    static final StructLayout VALUE =
            MemoryLayout.structLayout(
                    U.withName("kind"),
                    B.withName("boolean"),
                    pad(3),
                    J.withName("integer"),
                    D.withName("number"),
                    STRINGVIEW.withName("text"),
                    J.withName("object"));
    static final StructLayout ATTRIBUTE =
            MemoryLayout.structLayout(STRINGVIEW.withName("name"), STRINGVIEW.withName("value"));
    static final StructLayout NODES =
            MemoryLayout.structLayout(P.withName("data"), J.withName("length"));
    static final StructLayout POINT = MemoryLayout.structLayout(D.withName("x"), D.withName("y"));
    static final StructLayout RECT =
            MemoryLayout.structLayout(
                    D.withName("x"), D.withName("y"), D.withName("width"), D.withName("height"));
    static final StructLayout EVENT =
            MemoryLayout.structLayout(
                    STRINGVIEW.withName("type"),
                    STRINGVIEW.withName("key"),
                    STRINGVIEW.withName("code"),
                    STRINGVIEW.withName("text"),
                    STRINGVIEW.withName("value"),
                    J.withName("target"),
                    J.withName("current_target"),
                    J.withName("pointer_id"),
                    U.withName("modifiers"),
                    U.withName("location"),
                    U.withName("pointer_type"),
                    U.withName("buttons"),
                    U.withName("delta_mode"),
                    U.withName("button"),
                    D.withName("client_x"),
                    D.withName("client_y"),
                    D.withName("page_x"),
                    D.withName("page_y"),
                    D.withName("screen_x"),
                    D.withName("screen_y"),
                    D.withName("offset_x"),
                    D.withName("offset_y"),
                    D.withName("delta_x"),
                    D.withName("delta_y"),
                    D.withName("pressure"),
                    D.withName("tangential_pressure"),
                    D.withName("tilt_x"),
                    D.withName("tilt_y"),
                    D.withName("twist"),
                    D.withName("altitude"),
                    D.withName("azimuth"),
                    B.withName("cancelable"),
                    B.withName("default_prevented"),
                    B.withName("repeat"),
                    B.withName("is_composing"),
                    B.withName("is_primary"),
                    pad(3));
    static final StructLayout DIAGNOSTIC =
            MemoryLayout.structLayout(
                    U.withName("code"),
                    U.withName("severity"),
                    STRINGVIEW.withName("message"),
                    STRINGVIEW.withName("resource_uri"),
                    STRINGVIEW.withName("component_uri"),
                    STRINGVIEW.withName("binding_expression"),
                    STRINGVIEW.withName("property_path"),
                    J.withName("window_id"),
                    J.withName("operation_id"),
                    J.withName("native_error_code"),
                    B.withName("has_native_error"),
                    pad(7));
    static final StructLayout HOSTCALLBACKS =
            MemoryLayout.structLayout(
                    P.withName("user_data"),
                    P.withName("get_property"),
                    P.withName("set_property"),
                    P.withName("can_execute"),
                    P.withName("execute"),
                    P.withName("convert"),
                    P.withName("list_length"),
                    P.withName("list_item"),
                    P.withName("display"),
                    P.withName("equals"),
                    P.withName("create_component"),
                    P.withName("retain"),
                    P.withName("release"),
                    P.withName("error_message"),
                    P.withName("load_resource"),
                    P.withName("report"),
                    P.withName("dispatch_posted"),
                    P.withName("window_event"));
    static final StructLayout WINDOWOPTIONS =
            MemoryLayout.structLayout(
                    STRINGVIEW.withName("title"),
                    D.withName("width"),
                    D.withName("height"),
                    D.withName("min_width"),
                    D.withName("min_height"),
                    U.withName("chrome"),
                    B.withName("resizable"),
                    B.withName("initial_state"),
                    pad(2),
                    J.withName("owner"),
                    STRINGVIEW.withName("icon_path"));
    static final StructLayout OPERATIONRESULT =
            MemoryLayout.structLayout(
                    U.withName("outcome"),
                    U.withName("reason"),
                    U.withName("error"),
                    pad(4),
                    STRINGVIEW.withName("message"),
                    P.withName("value"),
                    J.withName("native_error"),
                    B.withName("has_native_error"),
                    pad(7));
    static final StructLayout COMPLETION =
            MemoryLayout.structLayout(
                    P.withName("context"), P.withName("complete"), P.withName("release"));
    static final StructLayout CAPABILITIES =
            MemoryLayout.structLayout(
                    J.withName("available"),
                    B.withName("can_disable_overwrite_confirmation"),
                    pad(7));
    static final StructLayout STORAGEITEMINFO =
            MemoryLayout.structLayout(
                    STRINGVIEW.withName("name"),
                    STRINGVIEW.withName("uri"),
                    STRINGVIEW.withName("local_path"),
                    U.withName("kind"),
                    pad(4));
    static final StructLayout FILEFILTER =
            MemoryLayout.structLayout(
                    STRINGVIEW.withName("name"),
                    P.withName("extensions"),
                    J.withName("extension_count"),
                    P.withName("mime_types"),
                    J.withName("mime_count"));
    static final StructLayout PICKEROPTIONS =
            MemoryLayout.structLayout(
                    U.withName("kind"),
                    B.withName("multiple"),
                    B.withName("overwrite"),
                    pad(2),
                    STRINGVIEW.withName("title"),
                    STRINGVIEW.withName("filename"),
                    STRINGVIEW.withName("extension"),
                    P.withName("folder"),
                    P.withName("filters"),
                    J.withName("filter_count"));
    static final StructLayout STORAGEITEMS =
            MemoryLayout.structLayout(P.withName("data"), J.withName("length"));
    static final StructLayout PREFERENCES =
            MemoryLayout.structLayout(U.withName("theme"), U.withName("motion"));
    static final StructLayout MESSAGEOPTIONS =
            MemoryLayout.structLayout(
                    STRINGVIEW.withName("title"),
                    STRINGVIEW.withName("text"),
                    U.withName("buttons"),
                    U.withName("default_button"));

    private final SymbolLookup symbols;
    private final Map<String, MethodHandle> functions = new HashMap<>();

    Abi(Path path) {
        symbols = SymbolLookup.libraryLookup(path.toAbsolutePath(), Arena.global());
        bind("abi_version", U);
        if ((int) call("abi_version") != 8)
            throw new DomleafException(ErrorCode.ABI_MISMATCH, "Expected Domleaf ABI 8.");
        bind("get_capabilities", U, P, COMPLETION, P);
        bind("dispatch", U, P, COMPLETION, P);
        bind("operation_cancel", U, P, J);
        bind("last_native_error", B, P);
        bind("last_error_message", BYTES);
        bind("bytes_free", null, BYTES);
        bind("new", U, P, P);
        bind("free", U, P);
        bind("window_open", U, P, STRINGVIEW, J, P, P);
        bind("window_set_title", U, P, J, STRINGVIEW);
        bind("window_resize", U, P, J, D, D);
        bind("window_set_state", U, P, J, U);
        bind("window_wait_open", U, P, J, COMPLETION, P);
        bind("pick", U, P, J, P, COMPLETION, P);
        bind("storage_item_retain", null, P);
        bind("storage_item_release", null, P);
        bind("storage_item_info", U, P, P);
        bind("desktop_open_uri", U, P, STRINGVIEW, COMPLETION, P);
        bind("desktop_open_item", U, P, P, COMPLETION, P);
        bind("desktop_reveal", U, P, P, COMPLETION, P);
        bind("preferences_current", U, P, P);
        bind("preferences_listen", U, P, P, P);
        bind("storage_open", U, P, P, U, COMPLETION, P);
        bind("stream_retain", null, P);
        bind("stream_release", null, P);
        bind("stream_io", U, P, U, P, J, P);
        bind("stream_submit", U, P, U, P, J, COMPLETION, P);
        bind("stream_operation_cancel", null, P);
        bind("stream_operation_id", J, P);
        bind("stream_operation_release", null, P);
        bind("stream_close", U, P, P);
        bind("show_message", U, P, J, P, COMPLETION, P);
        bind("window_request_close", U, P, J, COMPLETION, P);
        bind("request_exit", U, P, COMPLETION, P);
        bind("window_vote", U, P, J, J, B);
        bind("clipboard_get_text", U, P, J, COMPLETION, P);
        bind("clipboard_set_text", U, P, J, STRINGVIEW, COMPLETION, P);
        bind("run", U, P);
        bind("quit", U, P);
        bind("model_changed", U, P, J, STRINGVIEW);
        bind("wake", U, P);
        bind("window_update_dom", U, P, J, COMPLETION, P);
        bind("nodes_free", null, NODES);
        bind("dom_query", U, P, J, STRINGVIEW, B, P);
        bind("dom_parent", U, P, J, P);
        bind("dom_children", U, P, J, P);
        bind("dom_tag", U, P, J, P);
        bind("dom_get_text", U, P, J, P);
        bind("dom_set_text", U, P, J, STRINGVIEW);
        bind("dom_get_attribute", U, P, J, STRINGVIEW, P, P);
        bind("dom_set_attribute", U, P, J, STRINGVIEW, STRINGVIEW);
        bind("dom_remove_attribute", U, P, J, STRINGVIEW);
        bind("dom_create_element", U, P, STRINGVIEW, P);
        bind("dom_create_text", U, P, STRINGVIEW, P);
        bind("dom_insert", U, P, J, J, J);
        bind("dom_remove", U, P, J);
        bind("dom_focus", U, P, J);
        bind("dom_rect", U, P, J, P);
        bind("dom_scroll_position", U, P, J, P);
        bind("dom_scroll_to", U, P, J, D, D);
        bind("dom_scroll_into_view", U, P, J);
    }

    private void bind(String name, MemoryLayout result, MemoryLayout... args) {
        var descriptor =
                result == null
                        ? FunctionDescriptor.ofVoid(args)
                        : FunctionDescriptor.of(result, args);
        String symbol = "domleaf_" + name;
        var address = symbols.find(symbol)
                .orElseThrow(() -> new NoSuchElementException("Missing native export: " + symbol));
        functions.put(name, LINK.downcallHandle(address, descriptor));
    }

    static Object invoke(MethodHandle handle, Object... args) {
        try {
            return handle.invokeWithArguments(args);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    Object call(String name, Object... args) {
        return invoke(functions.get(name), args);
    }

    boolean tryWake(MemorySegment engine) {
        int status = (int) call("wake", engine);
        if (status != 0 && ErrorCode.of(status) == ErrorCode.INVALID_STATE) return false;
        check(status);
        return true;
    }

    void checked(String name, Object... args) {
        check((int) call(name, args));
    }

    private void check(int status) {
        if (status == 0) return;
        try (var arena = Arena.ofConfined()) {
            var message = (MemorySegment) call("last_error_message", arena);
            try {
                var number = arena.allocate(J);
                Long code = (byte) call("last_native_error", number) == 0 ? null : number.get(J, 0);
                throw new DomleafException(ErrorCode.of(status), text(message), code);
            } finally {
                call("bytes_free", message);
            }
        }
    }

    static MemorySegment view(Arena arena, String text) {
        return view(arena, text.getBytes(StandardCharsets.UTF_8));
    }

    static MemorySegment view(Arena arena, byte[] bytes) {
        var view = arena.allocate(STRINGVIEW);
        view.set(P, 0, bytes.length == 0 ? NIL : arena.allocateFrom(B, bytes));
        view.set(J, 8, bytes.length);
        return view;
    }

    static byte[] bytes(MemorySegment view) {
        long length = view.get(J, 8);
        return length == 0 ? new byte[0] : view.get(P, 0).reinterpret(length).toArray(B);
    }

    static String text(MemorySegment view) {
        return new String(bytes(view), StandardCharsets.UTF_8);
    }

    static void copy(MemorySegment dest, long offset, MemorySegment value) {
        MemorySegment.copy(value, 0, dest, offset, value.byteSize());
    }

    static MemorySegment stub(MethodHandle fn, FunctionDescriptor descriptor, Arena arena) {
        return LINK.upcallStub(fn, descriptor, arena);
    }

    static <T> T platform(java.util.function.Supplier<T> action) {
        if (!Thread.currentThread().isVirtual()) return action.get();
        var task = new java.util.concurrent.FutureTask<T>(action::get);
        Thread.ofPlatform().start(task);
        boolean interrupted = false;
        try {
            for (; ; ) {
                try {
                    return task.get();
                } catch (InterruptedException ex) {
                    interrupted = true;
                } catch (java.util.concurrent.ExecutionException ex) {
                    if (ex.getCause() instanceof RuntimeException error) throw error;
                    if (ex.getCause() instanceof Error error) throw error;
                    throw new IllegalStateException(ex.getCause());
                }
            }
        } finally {
            if (interrupted) Thread.currentThread().interrupt();
        }
    }
}