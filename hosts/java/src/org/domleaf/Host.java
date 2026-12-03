package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.lang.invoke.*;
import java.util.*;

final class Host {
    private final Application app;
    private final IdentityHashMap<Object, Entry> identities = new IdentityHashMap<>();
    private final Map<Long, Entry> objects = new HashMap<>();
    private long nextId;
    private String message = "";
    private String propertyPath, resourceUri;
    private Arena buffer;

    private static final class Entry {
        final long id;
        final Object object;
        int refs;

        Entry(long id, Object object) {
            this.id = id;
            this.object = object;
        }
    }

    Host(Application app) {
        this.app = app;
    }

    MemorySegment table(Arena arena) {
        var table = arena.allocate(HOSTCALLBACKS);
        bind(table, arena, "get_property", B, P, J, STRINGVIEW, P);
        bind(table, arena, "set_property", B, P, J, STRINGVIEW, P);
        bind(table, arena, "can_execute", B, P, J, P, P);
        bind(table, arena, "execute", B, P, J, P, P, P);
        bind(table, arena, "convert", B, P, STRINGVIEW, P, P);
        bind(table, arena, "list_length", B, P, J, P);
        bind(table, arena, "list_item", B, P, J, J, P);
        bind(table, arena, "display", B, P, J, P);
        bind(table, arena, "equals", B, P, J, J, P);
        bind(table, arena, "create_component", B, P, STRINGVIEW, P, J, P);
        bind(table, arena, "retain", null, P, J);
        bind(table, arena, "release", null, P, J);
        bind(table, arena, "error_message", null, P, P);
        bind(table, arena, "load_resource", B, P, STRINGVIEW, P, P);
        bind(table, arena, "report", null, P, P);
        bind(table, arena, "dispatch_posted", null, P);
        bind(table, arena, "window_event", null, P, J, U, STRINGVIEW, D, D, U, J);
        return table;
    }

    private void bind(
            MemorySegment table,
            Arena arena,
            String name,
            MemoryLayout result,
            MemoryLayout... args) {
        try {
            var descriptor =
                    result == null
                            ? FunctionDescriptor.ofVoid(args)
                            : FunctionDescriptor.of(result, args);
            var lookup = MethodHandles.lookup();
            var fn = lookup.findVirtual(Host.class, name, descriptor.toMethodType()).bindTo(this);
            var begin =
                    lookup.findVirtual(Host.class, "clear", MethodType.methodType(void.class))
                            .bindTo(this);
            var failed =
                    lookup.findVirtual(
                                    Host.class,
                                    "failed",
                                    MethodType.methodType(
                                            byte.class, String.class, Throwable.class))
                            .bindTo(this)
                            .bindTo(name);
            failed = failed.asType(MethodType.methodType(fn.type().returnType(), Throwable.class));
            fn =
                    MethodHandles.catchException(
                            MethodHandles.foldArguments(fn, begin), Throwable.class, failed);
            long offset = HOSTCALLBACKS.byteOffset(MemoryLayout.PathElement.groupElement(name));
            table.set(P, offset, stub(fn, descriptor, arena));
        } catch (ReflectiveOperationException error) {
            throw new ExceptionInInitializerError(error);
        }
    }

    void clear() {
        propertyPath = resourceUri = null;
        if (buffer != null) {
            buffer.close();
            buffer = null;
        }
    }

    private Arena buffer() {
        if (buffer == null) buffer = Arena.ofConfined();
        return buffer;
    }

    private byte failed(String name, Throwable error) {
        try {
            message = error.getMessage() == null ? error.getClass().getName() : error.getMessage();
            var code =
                    switch (name) {
                        case "set_property" -> Diagnostic.Code.BINDING_WRITE_FAILED;
                        case "get_property" ->
                                error instanceof NoSuchElementException
                                        ? Diagnostic.Code.MISSING_PROPERTY
                                        : Diagnostic.Code.BINDING_READ_FAILED;
                        case "list_item", "list_length", "equals", "create_component" ->
                                Diagnostic.Code.BINDING_READ_FAILED;
                        case "convert", "display" -> Diagnostic.Code.CONVERSION_FAILED;
                        case "can_execute", "execute" -> Diagnostic.Code.COMMAND_FAILED;
                        case "load_resource" -> Diagnostic.Code.RESOURCE_FAILED;
                        default -> Diagnostic.Code.INTERNAL_FAILURE;
                    };
            if (name.equals("execute")
                    || name.equals("window_event")
                    || name.equals("dispatch_posted")
                    || name.equals("retain")
                    || name.equals("release")
                    || name.equals("report")) app.fail(error);
            if (!name.equals("report"))
                app.report(
                        new Diagnostic(
                                code,
                                Diagnostic.Severity.ERROR,
                                message,
                                resourceUri,
                                null,
                                null,
                                propertyPath,
                                null,
                                null,
                                null,
                                error));
        } catch (Throwable nested) {
            message = "Host callback failed.";
            try {
                app.fail(nested);
            } catch (Throwable ignored) {
            }
        }
        return 0;
    }

    synchronized long acquire(Object obj) {
        if (obj == null) return 0;
        var entry = identities.get(obj);
        if (entry == null) {
            entry = new Entry(++nextId, obj);
            identities.put(obj, entry);
            objects.put(entry.id, entry);
            if (obj instanceof Model m) m.application = app;
            if (obj instanceof ObservableList<?> list) list.application = app;
        }
        entry.refs++;
        return entry.id;
    }

    synchronized long id(Object obj) {
        var e = identities.get(obj);
        return e == null ? 0 : e.id;
    }

    private synchronized Object object(long id) {
        return objects.get(id).object;
    }

    private synchronized void retain(MemorySegment ctx, long id) {
        objects.get(id).refs++;
    }

    synchronized void release(MemorySegment ctx, long id) {
        var e = objects.get(id);
        if (--e.refs == 0) {
            objects.remove(id);
            identities.remove(e.object);
            if (e.object instanceof Model m) m.application = null;
            if (e.object instanceof ObservableList<?> list) list.application = null;
        }
    }

    private Object read(MemorySegment pointer) {
        if (pointer.equals(NIL)) return null;
        var v = pointer.reinterpret(VALUE.byteSize());
        return switch (v.get(U, 0)) {
            case 0 -> null;
            case 1 -> v.get(B, 4) != 0;
            case 2 -> v.get(J, 8);
            case 3 -> v.get(D, 16);
            case 4 -> text(v.asSlice(24, 16));
            case 5 -> object(v.get(J, 40));
            default -> throw new IllegalArgumentException("Unknown binding value.");
        };
    }

    private void write(MemorySegment pointer, Object value) {
        var v = pointer.reinterpret(VALUE.byteSize());
        if (value == null) v.set(U, 0, 0);
        else if (value instanceof Boolean b) {
            v.set(U, 0, 1);
            v.set(B, 4, (byte) (b ? 1 : 0));
        } else if (value instanceof Long
                || value instanceof Integer
                || value instanceof Short
                || value instanceof Byte) {
            v.set(U, 0, 2);
            v.set(J, 8, ((Number) value).longValue());
        } else if (value instanceof Float || value instanceof Double) {
            v.set(U, 0, 3);
            v.set(D, 16, ((Number) value).doubleValue());
        } else if (value instanceof String s) {
            v.set(U, 0, 4);
            copy(v, 24, view(buffer(), s));
        } else {
            v.set(U, 0, 5);
            v.set(J, 40, acquire(value));
        }
    }

    private byte get_property(MemorySegment ctx, long id, MemorySegment name, MemorySegment out) {
        propertyPath = text(name);
        write(out, ((Model) object(id)).read(propertyPath));
        return 1;
    }

    private byte set_property(MemorySegment ctx, long id, MemorySegment name, MemorySegment value) {
        propertyPath = text(name);
        ((Model) object(id)).write(propertyPath, read(value));
        return 1;
    }

    private byte can_execute(MemorySegment ctx, long id, MemorySegment p, MemorySegment out) {
        out.reinterpret(1).set(B, 0, (byte) (((Command) object(id)).canExecute(read(p)) ? 1 : 0));
        return 1;
    }

    private byte execute(
            MemorySegment ctx,
            long id,
            MemorySegment p,
            MemorySegment event,
            MemorySegment handle) {
        var doc = new Document(app.lib, handle);
        var snapshot = event.equals(NIL) ? null : new DomEvent(doc, event);
        try {
            ((Command) object(id)).execute(read(p), snapshot);
        } finally {
            if (snapshot != null && snapshot.cancelable)
                event.reinterpret(EVENT.byteSize())
                        .set(B, 265, (byte) (snapshot.defaultPrevented() ? 1 : 0));
            doc.end();
        }
        return 1;
    }

    private byte convert(
            MemorySegment ctx, MemorySegment name, MemorySegment p, MemorySegment out) {
        write(out, app.convert(text(name), read(p)));
        return 1;
    }

    private byte list_length(MemorySegment ctx, long id, MemorySegment out) {
        out.reinterpret(8).set(J, 0, object(id) instanceof List<?> list ? list.size() : -1L);
        return 1;
    }

    private byte list_item(MemorySegment ctx, long id, long index, MemorySegment out) {
        write(out, ((List<?>) object(id)).get(Math.toIntExact(index)));
        return 1;
    }

    private byte display(MemorySegment ctx, long id, MemorySegment out) {
        copy(out.reinterpret(16), 0, view(buffer(), String.valueOf(object(id))));
        return 1;
    }

    private byte equals(MemorySegment ctx, long left, long right, MemorySegment out) {
        out.reinterpret(1).set(B, 0, (byte) (Objects.equals(object(left), object(right)) ? 1 : 0));
        return 1;
    }

    private byte create_component(
            MemorySegment ctx,
            MemorySegment name,
            MemorySegment attrs,
            long count,
            MemorySegment out) {
        var values = new TreeMap<String, String>(String.CASE_INSENSITIVE_ORDER);
        var data = attrs.reinterpret(count * ATTRIBUTE.byteSize());
        for (long i = 0; i < count; i++) {
            var attr = data.asSlice(i * 32, 32);
            values.put(text(attr.asSlice(0, 16)), text(attr.asSlice(16, 16)));
        }
        write(out, app.component(text(name), Collections.unmodifiableMap(values)));
        return 1;
    }

    private void error_message(MemorySegment ctx, MemorySegment out) {
        copy(out.reinterpret(16), 0, view(buffer(), message));
    }

    private byte load_resource(
            MemorySegment ctx, MemorySegment uri, MemorySegment out, MemorySegment found)
            throws Exception {
        resourceUri = text(uri);
        var address = java.net.URI.create(resourceUri);
        if (!"memory".equals(address.getScheme()) || address.getAuthority() != null)
            throw new IllegalArgumentException("Invalid resource URI.");
        String path = address.getPath().substring(1);
        for (String part : path.split("/", -1)) {
            if (part.isEmpty()
                    || part.equals("..")
                    || part.equals(".")
                    || part.contains("\\")
                    || part.contains(":"))
                throw new IllegalArgumentException("Invalid resource path.");
        }
        byte[] data = app.resources.load(path);
        found.reinterpret(1).set(B, 0, (byte) (data == null ? 0 : 1));
        if (data != null) copy(out.reinterpret(16), 0, view(buffer(), data));
        return 1;
    }

    private void report(MemorySegment ctx, MemorySegment pointer) {
        var d = pointer.reinterpret(DIAGNOSTIC.byteSize());
        app.report(
                new Diagnostic(
                        Diagnostic.Code.values()[d.get(U, 0) - 1],
                        Diagnostic.Severity.values()[d.get(U, 4) - 1],
                        text(d.asSlice(8, 16)),
                        optional(d, 24),
                        optional(d, 40),
                        optional(d, 56),
                        optional(d, 72),
                        d.get(J, 88) == 0 ? null : d.get(J, 88),
                        d.get(J, 96) == 0 ? null : d.get(J, 96),
                        d.get(B, 112) == 0 ? null : d.get(J, 104),
                        null));
    }

    private String optional(MemorySegment d, int offset) {
        String s = text(d.asSlice(offset, 16));
        return s.isEmpty() ? null : s;
    }

    private void dispatch_posted(MemorySegment ctx) {
        app.dispatcher().dispatch();
    }

    private void window_event(
            MemorySegment ctx,
            long id,
            int kind,
            MemorySegment detail,
            double w,
            double h,
            int state,
            long ticket) {
        app.windowEvent(id, kind, w, h, state, ticket);
    }
}