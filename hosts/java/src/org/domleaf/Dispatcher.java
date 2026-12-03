package org.domleaf;

import java.util.ArrayDeque;
import java.util.Objects;
import java.util.function.Supplier;

/** Runs work on the application's UI thread. */
public final class Dispatcher {
    private final Application app;
    private final Thread thread = Thread.currentThread();
    private final ArrayDeque<Runnable> queue = new ArrayDeque<>();

    Dispatcher(Application app) {
        this.app = app;
    }

    /**
     * Checks whether the caller is on the application's UI thread.
     *
     * @return True if the calling thread owns the application.
     */
    public boolean checkAccess() {
        return Thread.currentThread() == thread;
    }

    /**
     * Checks that the caller is on the application's UI thread.
     *
     * @throws DomleafException The calling thread is not the UI thread.
     */
    public void verifyAccess() {
        if (!checkAccess())
            throw new DomleafException(
                    ErrorCode.WRONG_THREAD, "This operation requires the UI thread.");
    }

    /**
     * Queues work from any thread. Accepted work still in the queue can be discarded at shutdown.
     *
     * @param action Work to run on the UI thread.
     * @return True if the application accepted the callback.
     */
    public boolean post(Runnable action) {
        Objects.requireNonNull(action);
        return Abi.platform(
                () -> {
                    synchronized (app.gate) {
                        if (app.stopping) return false;
                        app.lib.checked("wake", app.engine);
                        queue.add(action);
                        return true;
                    }
                });
    }

    /**
     * Queues the callback on the UI thread. Its result or exception completes the operation. Cancellation does not interrupt user code that has started.
     *
     * @param <T> Type of the callback result.
     * @param action Function to invoke on the UI thread.
     * @return Completes with the callback's result, or faults if the callback throws.
     */
    public <T> Operation<T> invoke(Supplier<T> action) {
        return Abi.platform(() -> app.submit(true, "dispatch", p -> action.get()));
    }

    void dispatch() {
        Runnable action;
        synchronized (app.gate) {
            action = app.stopping ? null : queue.poll();
        }
        if (action != null) action.run();
    }

    void stop() {
        synchronized (app.gate) {
            queue.clear();
        }
    }
}