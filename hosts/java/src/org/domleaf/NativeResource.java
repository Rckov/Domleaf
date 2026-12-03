package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.MemorySegment;
import java.lang.ref.Cleaner;
import java.util.function.Function;

/** Package-private ownership of a retained storage grant or stream. */
abstract class NativeResource {
    private static final Cleaner CLEANER = Cleaner.create();
    final Abi lib;
    private final String retain, release;
    private MemorySegment handle;
    private final Cleaner.Cleanable cleanup;

    NativeResource(Abi lib, MemorySegment handle, String kind) {
        this.lib = lib;
        this.handle = handle;
        retain = kind + "_retain";
        release = kind + "_release";
        lib.call(retain, handle);
        String drop = release;
        cleanup = CLEANER.register(this, () -> lib.call(drop, handle));
    }

    final <T> T use(Function<MemorySegment, T> action) {
        MemorySegment borrowed;
        synchronized (this) {
            if (handle.equals(NIL))
                throw new DomleafException(ErrorCode.DISPOSED, "Resource closed.");
            borrowed = handle;
            lib.call(retain, borrowed);
        }
        try {
            return action.apply(borrowed);
        } finally {
            lib.call(release, borrowed);
        }
    }

    final synchronized void drop() {
        handle = NIL;
        cleanup.clean();
    }
}