package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.Objects;

/** Engine-independent file stream. Operations are sequential; cancellation does not undo completed writes. */
public final class StorageStream extends NativeResource implements AutoCloseable {
    private Operation<Void> closing;

    StorageStream(Abi lib, MemorySegment handle) {
        super(lib, handle, "stream");
    }

    /**
     * Read up to count bytes. An empty result for a positive count means EOF.
     *
     * @param count Maximum number of bytes to read.
     * @return The bytes read, empty at end of stream for a positive count.
     */
    public byte[] read(int count) {
        if (count < 0) throw new IllegalArgumentException("Negative read size.");
        return Abi.platform(
                () ->
                        use(
                                h -> {
                                    try (var a = Arena.ofConfined()) {
                                        var buffer = a.allocate(Math.max(1, count));
                                        var size = a.allocate(J);
                                        lib.checked("stream_io", h, 1, buffer, (long) count, size);
                                        return buffer.asSlice(0, size.get(J, 0)).toArray(B);
                                    }
                                }));
    }

    /**
     * Write all bytes before returning.
     *
     * @param data Bytes to write.
     */
    public void write(byte[] data) {
        output(2, Objects.requireNonNull(data));
    }

    /** Flush pending writes before returning. */
    public void flush() {
        output(3, null);
    }

    private void output(int kind, byte[] data) {
        Abi.platform(
                () ->
                        use(
                                h -> {
                                    try (var a = Arena.ofConfined()) {
                                        lib.checked(
                                                "stream_io",
                                                h,
                                                kind,
                                                data == null ? NIL : a.allocateFrom(B, data),
                                                data == null ? 0L : (long) data.length,
                                                a.allocate(J));
                                        return null;
                                    }
                                }));
    }

    private <T> Operation<T> submit(
            int kind,
            int length,
            byte[] data,
            java.util.function.Function<MemorySegment, T> decode) {
        if (length < 0) throw new IllegalArgumentException("Negative byte count.");
        return Abi.platform(
                () ->
                        use(
                                h -> {
                                    try (var a = Arena.ofConfined()) {
                                        var buffer = data == null ? NIL : a.allocateFrom(B, data);
                                        return Operation.start(
                                                lib,
                                                (cb, out) ->
                                                        lib.checked(
                                                                "stream_submit",
                                                                h,
                                                                kind,
                                                                buffer,
                                                                (long) length,
                                                                cb,
                                                                out),
                                                decode,
                                                null,
                                                true);
                                    }
                                }));
    }

    /**
     * Queue a cancelable sequential read. An empty result for a positive count means EOF.
     *
     * @param count Maximum number of bytes to read.
     * @return Completes with the bytes read, empty at end of stream for a positive count.
     */
    public Operation<byte[]> readAsync(int count) {
        return submit(1, count, null, p -> bytes(p.reinterpret(16)));
    }

    /**
     * Queue a cancelable write. The native executor copies the input before submission returns.
     *
     * @param data Bytes to write.
     * @return Completes when all bytes have been written.
     */
    public Operation<Void> writeAsync(byte[] data) {
        return submit(2, data.length, data, p -> null);
    }

    /**
     * Queue a flush behind previously submitted writes.
     *
     * @return Completes when pending writes have been flushed.
     */
    public Operation<Void> flushAsync() {
        return submit(3, 0, null, p -> null);
    }

    /**
     * Request closure without blocking the I/O callback thread. Completes after pending I/O ends.
     *
     * @return Completes after pending I/O ends.
     */
    public Operation<Void> closeAsync() {
        return Abi.platform(
                () -> {
                    synchronized (this) {
                        if (closing == null) {
                            closing =
                                    use(
                                            h ->
                                                    Operation.start(
                                                            lib,
                                                            (cb, out) ->
                                                                    lib.checked(
                                                                            "stream_close", h, cb),
                                                            p -> null,
                                                            null,
                                                            false));
                            drop();
                        }
                        return closing;
                    }
                });
    }

    /** Begin closing the stream. Use closeAsync to wait for pending I/O. */
    @Override
    public void close() {
        closeAsync();
    }
}