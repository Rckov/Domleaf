package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.lang.invoke.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.*;

/**
 * An accepted request. Engine completions run on the UI thread, stream completions on an I/O callback thread.
 *
 * @param <T> Type of the successful result.
 */
public final class Operation<T> {
    /** Identifies what canceled an operation. */
    public enum Reason {
        /** The caller requested cancellation. */
        REQUESTED,
        /** The owning window closed. */
        OWNER_CLOSED,
        /** The application began shutting down. */
        APPLICATION_STOPPING
    }

    /** Reports why an SDK operation was canceled. */
    public static final class Canceled extends CancellationException {
        /** Cancellation reason reported by the runtime. */
        private final Reason reason;

        Canceled(int code) {
            super(Reason.values()[code - 1].name());
            reason = Reason.values()[code - 1];
        }

        /** {@return cause of cancellation} */
        public Reason reason() {
            return reason;
        }
    }

    private final CompletableFuture<T> future = new CompletableFuture<>();
    private Runnable cancel, release;
    private boolean terminal;
    private long id;

    private Operation() {}

    /** {@return the engine or stream operation ID, or zero for a stream-close notification} */
    public long id() {
        return id;
    }

    /**
     * Observe the terminal result. Avoid blocking the thread that will deliver it.
     *
     * @return A stage that observes the terminal result.
     */
    public CompletionStage<T> stage() {
        return future.minimalCompletionStage();
    }

    /** Request cancellation from any thread. A completed result remains observable. */
    public void requestCancel() {
        Abi.platform(
                () -> {
                    synchronized (this) {
                        if (cancel != null) cancel.run();
                    }
                    return null;
                });
    }

    private synchronized void attach(long id, Runnable cancel, Runnable release) {
        this.id = id;
        if (terminal) {
            if (release != null) release.run();
        } else {
            this.cancel = cancel;
            this.release = release;
        }
    }

    private synchronized void finish() {
        terminal = true;
        cancel = null;
        if (release != null) {
            release.run();
            release = null;
        }
    }

    @FunctionalInterface
    interface Start {
        void submit(MemorySegment callbacks, MemorySegment out);
    }

    // Keep the stream alive until release so its cleaner cannot cancel accepted I/O.
    private record Pending<T>(
            Operation<T> operation, Function<MemorySegment, T> decode, StorageStream stream) {
        void complete(MemorySegment p) {
            try {
                var r = p.reinterpret(OPERATIONRESULT.byteSize());
                T value =
                        switch (r.get(U, 0)) {
                            case 1 -> decode.apply(r.get(P, 32));
                            case 2 -> throw new Canceled(r.get(U, 4));
                            default ->
                                    throw new DomleafException(
                                            ErrorCode.of(r.get(U, 8)),
                                            text(r.asSlice(16, 16)),
                                            r.get(B, 48) == 0 ? null : r.get(J, 40));
                        };
                operation.future.complete(value);
            } catch (Throwable error) {
                operation.future.completeExceptionally(error);
            }
        }
    }

    private static final ConcurrentMap<Long, Pending<?>> PENDING = new ConcurrentHashMap<>();
    private static final AtomicLong NEXT = new AtomicLong();
    private static final MemorySegment COMPLETE, RELEASE;

    static {
        try {
            var lookup = MethodHandles.lookup();
            var complete = FunctionDescriptor.ofVoid(P, J, P);
            var release = FunctionDescriptor.ofVoid(P);
            COMPLETE =
                    stub(
                            lookup.findStatic(
                                    Operation.class, "completed", complete.toMethodType()),
                            complete,
                            Arena.global());
            RELEASE =
                    stub(
                            lookup.findStatic(Operation.class, "released", release.toMethodType()),
                            release,
                            Arena.global());
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    private static void completed(MemorySegment key, long id, MemorySegment result) {
        try {
            PENDING.get(key.address()).complete(result);
        } catch (Throwable failure) {
            reportCallbackFailure(failure);
        }
    }

    private static void released(MemorySegment key) {
        try {
            var pending = PENDING.remove(key.address());
            pending.operation.finish();
        } catch (Throwable failure) {
            reportCallbackFailure(failure);
        }
    }

    private static void reportCallbackFailure(Throwable failure) {
        Thread thread = Thread.currentThread();
        try {
            thread.getUncaughtExceptionHandler().uncaughtException(thread, failure);
        } catch (Throwable ignored) {
            // FFM upcalls cannot propagate an exception from the uncaught-exception handler.
        }
    }

    static <T> Operation<T> start(
            Abi lib,
            Start submission,
            Function<MemorySegment, T> decode,
            LongConsumer cancel,
            StorageStream stream) {
        var op = new Operation<T>();
        try (var arena = Arena.ofConfined()) {
            var cb = arena.allocate(COMPLETION);
            var out = arena.allocate(J);
            long key = NEXT.incrementAndGet();
            cb.set(P, 0, MemorySegment.ofAddress(key));
            cb.set(P, 8, COMPLETE);
            cb.set(P, 16, RELEASE);
            PENDING.put(key, new Pending<>(op, decode, stream));
            try {
                submission.submit(cb, out);
            } catch (Throwable error) {
                PENDING.remove(key);
                throw error;
            }
            if (stream != null) {
                var handle = out.get(P, 0);
                op.attach(
                        (long) lib.call("stream_operation_id", handle),
                        () -> lib.call("stream_operation_cancel", handle),
                        () -> lib.call("stream_operation_release", handle));
            } else {
                long id = out.get(J, 0);
                op.attach(id, cancel == null ? null : () -> cancel.accept(id), null);
            }
        }
        return op;
    }
}