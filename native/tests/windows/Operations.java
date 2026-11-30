import java.lang.foreign.*;
import java.lang.invoke.*;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

public final class Operations {
    static final Linker LINK = Linker.nativeLinker();
    static final AddressLayout P = ValueLayout.ADDRESS;
    static final ValueLayout.OfInt U = ValueLayout.JAVA_INT;
    static final ValueLayout.OfLong ID = ValueLayout.JAVA_LONG;
    static final ValueLayout.OfByte B = ValueLayout.JAVA_BYTE;
    static final StructLayout VIEW = MemoryLayout.structLayout(P, ID);
    static final StructLayout CALLBACKS = MemoryLayout.structLayout(P, P, P);
    static final StructLayout RESULT = MemoryLayout.structLayout(U, U, U, MemoryLayout.paddingLayout(4), VIEW, P, ID, ValueLayout.JAVA_BYTE, MemoryLayout.paddingLayout(7));
    static final List<String> events = new ArrayList<>();
    static long owner, accepted;

    static void complete(MemorySegment context, long operation, MemorySegment borrowed) {
        MemorySegment result = borrowed.reinterpret(RESULT.byteSize());
        boolean success = Thread.currentThread().threadId() == owner && operation == accepted
            && context.address() == 17 && result.get(U, 0) == 1 && result.get(P, 32).address() != 0;
        events.add(success ? "success" : "invalid completion");
    }

    static void release(MemorySegment context) {
        events.add(context.address() == 17 && Thread.currentThread().threadId() == owner ? "release" : "invalid release");
    }

    static MethodHandle function(SymbolLookup dll, String name, FunctionDescriptor type) {
        return LINK.downcallHandle(dll.find(name).orElseThrow(), type);
    }

    static void check(boolean ok) {
        if (!ok) throw new AssertionError("ABI check failed: " + events);
    }

    static MemorySegment modelHost(Arena arena) {
        var signatures = List.of(
            FunctionDescriptor.of(B,P,ID,VIEW,P), FunctionDescriptor.of(B,P,ID,VIEW,P),
            FunctionDescriptor.of(B,P,ID,P,P), FunctionDescriptor.of(B,P,ID,P,P,P),
            FunctionDescriptor.of(B,P,VIEW,P,P), FunctionDescriptor.of(B,P,ID,P),
            FunctionDescriptor.of(B,P,ID,ID,P), FunctionDescriptor.of(B,P,ID,P),
            FunctionDescriptor.of(B,P,ID,ID,P), FunctionDescriptor.of(B,P,VIEW,P,ID,P),
            FunctionDescriptor.ofVoid(P,ID), FunctionDescriptor.ofVoid(P,ID), FunctionDescriptor.ofVoid(P,P),
            FunctionDescriptor.of(B,P,VIEW,P,P), FunctionDescriptor.ofVoid(P,P),
            FunctionDescriptor.ofVoid(P), FunctionDescriptor.ofVoid(P,ID,U,VIEW,ValueLayout.JAVA_DOUBLE,ValueLayout.JAVA_DOUBLE,U,ID)
        );
        var table = arena.allocate(MemoryLayout.sequenceLayout(1 + signatures.size(), P));
        for (int i = 0; i < signatures.size(); i++) {
            var descriptor = signatures.get(i);
            var callback = LINK.upcallStub(MethodHandles.empty(descriptor.toMethodType()), descriptor, arena);
            table.setAtIndex(P, i + 1, callback);
        }
        return table;
    }

    public static void main(String[] args) throws Throwable {
        owner = Thread.currentThread().threadId();
        try (var arena = Arena.ofConfined()) {
            var dll = SymbolLookup.libraryLookup(Path.of(args[0]).toAbsolutePath(), arena);
            check((int)function(dll, "domleaf_abi_version", FunctionDescriptor.of(U)).invokeExact() == 8);
            check(CALLBACKS.byteSize() == 24 && RESULT.byteSize() == 56 && RESULT.byteAlignment() == 8);
            var ole = SymbolLookup.libraryLookup(Path.of(System.getenv("SystemRoot"), "System32", "ole32.dll"), arena);
            check((int)function(ole, "CoInitializeEx", FunctionDescriptor.of(U,P,U)).invokeExact(MemorySegment.NULL,2) >= 0);
            try {
                var out = arena.allocate(P);
                check((int)function(dll, "domleaf_new", FunctionDescriptor.of(U,P,P)).invokeExact(modelHost(arena),out) == 0);
                var engine = out.get(P,0);
                try {
                    var completeType = FunctionDescriptor.ofVoid(P,ID,P);
                    var releaseType = FunctionDescriptor.ofVoid(P);
                    var lookup = MethodHandles.lookup();
                    var callbacks = arena.allocate(CALLBACKS);
                    callbacks.setAtIndex(P,0,MemorySegment.ofAddress(17));
                    callbacks.setAtIndex(P,1,LINK.upcallStub(lookup.findStatic(Operations.class,"complete",completeType.toMethodType()),completeType,arena));
                    callbacks.setAtIndex(P,2,LINK.upcallStub(lookup.findStatic(Operations.class,"release",releaseType.toMethodType()),releaseType,arena));
                    var operation = arena.allocate(ID);
                    check((int)function(dll,"domleaf_get_capabilities",FunctionDescriptor.of(U,P,CALLBACKS,P))
                        .invokeExact(engine,callbacks,operation) == 0);
                    accepted = operation.get(ID,0);
                    check(accepted != 0 && events.isEmpty());
                    check((int)function(dll,"domleaf_run",FunctionDescriptor.of(U,P)).invokeExact(engine) == 0);
                } finally {
                    check((int)function(dll,"domleaf_free",FunctionDescriptor.of(U,P)).invokeExact(engine) == 0);
                }
            } finally {
                function(ole,"CoUninitialize",FunctionDescriptor.ofVoid()).invokeExact();
            }
            check(events.equals(List.of("success","release")));
            System.out.println("PASS Java ABI8 operation ownership");
        }
    }
}
