package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.*;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.*;

/** A UI-thread handle to a window. Native size and state are absent before opening. Read-only snapshots remain available after closure. */
public final class Window {
    /** Presentation of the native window. */
    public enum State {
        /** Displays the window at its restored size. */
        NORMAL,
        /** Minimizes the window. */
        MINIMIZED,
        /** Expands the window to the available work area. */
        MAXIMIZED
    }

    /** Lifecycle of a window handle on its application thread. */
    public enum Lifecycle {
        /** The application accepted the request to create the window. */
        OPENING,
        /** The native window has opened. */
        OPEN,
        /** A close decision is outstanding. */
        CLOSE_PENDING,
        /** The window is closed or its creation was canceled. */
        CLOSED,
        /** The native window could not open. */
        FAILED
    }

    /**
     * A width and height in CSS pixels.
     *
     * @param width Horizontal extent in CSS pixels.
     * @param height Vertical extent in CSS pixels.
     */
    public record Size(double width, double height) {}

    /** Initial settings copied when an application accepts a window. Sizes are CSS pixels. The owner, if specified, must be open in the same application. */
    public static final class Options {
        /** Creates a resizable window configuration with a 960 by 640 client area. */
        public Options() {}

        /** Caption displayed by the platform. */
        public String title = "";

        /** Local icon path, or an empty string for the default. */
        public String iconPath = "";

        /** Requested initial client dimensions in CSS pixels. */
        public double width = 960, height = 640;

        /** Minimum client dimensions in CSS pixels. Zero leaves that axis unconstrained. */
        public double minWidth, minHeight;

        /** Let the view supply the window frame. */
        public boolean customChrome;

        /** Whether the user can resize the window. */
        public boolean resizable = true;

        /** Initial presentation requested from Windows. */
        public State state = State.NORMAL;

        /** Owning window, or null for an independent window. */
        public Window owner;
    }

    final Application app;
    private final long id;
    private final String page;
    private final Object model;
    private final Window owner;
    private final Dialogs dialogs = new Dialogs(this);
    private final Clipboard clipboard = new Clipboard(this);
    private final Map<Object, Runnable> opened = new LinkedHashMap<>(), closed = new LinkedHashMap<>();
    private final Map<Object, Consumer<CloseDecision>> closing = new LinkedHashMap<>();
    private final Map<Object, BiConsumer<Size, Size>> resized = new LinkedHashMap<>();
    private final Map<Object, BiConsumer<State, State>> presented = new LinkedHashMap<>();
    private String title;
    private Lifecycle lifecycle = Lifecycle.OPENING;
    private State state;
    private Size size;
    private CloseDecision decision;

    Window(Application app, long id, String page, Object model, Options options) {
        this.app = app;
        this.id = id;
        this.page = page;
        this.model = model;
        title = options.title;
        owner = options.owner;
    }

    /** {@return identifier assigned to the window by its application} */
    public long id() {
        app.dispatcher().verifyAccess();
        return id;
    }

    /** {@return resource address of the window's initial document} */
    public String page() {
        return page;
    }

    /** {@return root model used by bindings in the page} */
    public Object model() {
        return model;
    }

    /** {@return owning window, or null for an independent window} */
    public Window owner() {
        return owner;
    }

    /** {@return caption displayed by the platform} */
    public String title() {
        app.dispatcher().verifyAccess();
        return title;
    }

    /** {@return the creation and closure state observed on the UI thread} */
    public Lifecycle lifecycle() {
        app.dispatcher().verifyAccess();
        return lifecycle;
    }

    /** {@return observed native presentation, or null before the first snapshot} */
    public State state() {
        app.dispatcher().verifyAccess();
        return state;
    }

    /** {@return current client area in CSS pixels, or null before a native size is available} */
    public Size clientSize() {
        app.dispatcher().verifyAccess();
        return size;
    }

    /**
     * Request a caption change on the UI thread.
     *
     * @param title New window caption.
     */
    public void setTitle(String title) {
        try (var a = Arena.ofConfined()) {
            app.call("window_set_title", id, view(a, title));
            this.title = title;
        }
    }

    /**
     * Requests a new size in CSS pixels on the UI thread. clientSize changes after OS confirmation.
     *
     * @param width Requested client width in CSS pixels.
     * @param height Requested client height in CSS pixels.
     */
    public void resize(double width, double height) {
        app.call("window_resize", id, width, height);
    }

    /**
     * Requests a state transition on the UI thread. The observed state tracks the OS-confirmed value.
     *
     * @param value Requested presentation of the native window.
     */
    public void setState(State value) {
        app.call("window_set_state", id, value.ordinal());
    }

    /** {@return dialogs owned by this window} */
    public Dialogs dialogs() {
        return dialogs;
    }

    /** {@return the system text clipboard for use on this window's UI thread} */
    public Clipboard clipboard() {
        return clipboard;
    }

    /**
     * Registers a handler for the event raised after the native window opens.
     *
     * @param fn Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Application.Subscription onOpened(Runnable fn) {
        return Application.subscribe(opened, fn, app.dispatcher());
    }

    /**
     * Registers a handler that runs once after destruction of a window that successfully opened, including force shutdown.
     *
     * @param fn Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Application.Subscription onClosed(Runnable fn) {
        return Application.subscribe(closed, fn, app.dispatcher());
    }

    /**
     * Registers a handler for the event raised on the UI thread to collect the window's close decision.
     *
     * @param fn Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Application.Subscription onClosing(Consumer<CloseDecision> fn) {
        return Application.subscribe(closing, fn, app.dispatcher());
    }

    /**
     * Registers a handler for the event raised when the client area changes size. The handler receives the previous and current sizes.
     *
     * @param fn Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Application.Subscription onSizeChanged(BiConsumer<Size, Size> fn) {
        return Application.subscribe(resized, fn, app.dispatcher());
    }

    /**
     * Registers a handler for the event raised when the native presentation changes. The handler receives the previous and current states.
     *
     * @param fn Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Application.Subscription onStateChanged(BiConsumer<State, State> fn) {
        return Application.subscribe(presented, fn, app.dispatcher());
    }

    /**
     * Waits for native opening. This method can be called from another thread.
     *
     * @return Completes when the native window opens. Canceling the wait leaves the opening request in place.
     */
    public Operation<Void> waitForOpen() {
        return Abi.platform(() -> app.submit(true, "window_wait_open", p -> null, id));
    }

    /**
     * Requests closure on the UI thread. Concurrent requests share the decision. Forced shutdown cancels pending requests.
     *
     * @return Completes with true if closing commits, or false if an affected window vetoes it.
     */
    public Operation<Boolean> requestClose() {
        var op =
                app.submit(false, "window_request_close", p -> p.reinterpret(1).get(B, 0) != 0, id);
        if (lifecycle == Lifecycle.OPENING) lifecycle = Lifecycle.CLOSED;
        return op;
    }

    /**
     * Runs a function on the UI thread with access to the window's document. Copy any data needed after the callback returns.
     *
     * @param <T> Type of the callback result.
     * @param action Work to perform while the document is available.
     * @return Completes with the callback's result, or faults if the callback throws.
     */
    public <T> Operation<T> updateDom(Function<Document, T> action) {
        Objects.requireNonNull(action);
        return app.submit(
                false,
                "window_update_dom",
                p -> {
                    var doc = new Document(app.lib, p);
                    try {
                        T result = action.apply(doc);
                        if (result instanceof CompletionStage<?>)
                            throw new IllegalArgumentException(
                                    "DOM callbacks must finish synchronously.");
                        return result;
                    } finally {
                        doc.end();
                    }
                },
                id);
    }

    /** A window's pending close decision. A deferral keeps the decision open after the event handler returns. */
    public final class CloseDecision {
        private long ticket;
        private int remaining = 1;
        private boolean dispatching = true, veto;

        private CloseDecision(long ticket) {
            this.ticket = ticket;
        }

        /** Vetoes this close attempt on the UI thread. */
        public void veto() {
            app.dispatcher().verifyAccess();
            if (ticket == 0) throw new IllegalStateException("Decision ended.");
            veto = true;
        }

        /**
         * Acquire on the UI thread during the synchronous event. Complete on any thread.
         *
         * @return A deferral that completes when closed.
         */
        public AutoCloseable defer() {
            app.dispatcher().verifyAccess();
            if (!dispatching) throw new IllegalStateException("Closing event ended.");
            remaining++;
            var done = new AtomicBoolean();
            return () -> {
                if (!done.compareAndSet(false, true)) return;
                if (app.dispatcher().checkAccess()) finish();
                else app.dispatcher().post(this::finish);
            };
        }

        private void finish() {
            if (--remaining == 0 && ticket != 0) {
                long vote = ticket;
                ticket = 0;
                if (!app.stopping) app.call("window_vote", id, vote, (byte) (veto ? 0 : 1));
            }
        }
    }

    void event(int kind, double width, double height, int value, long ticket) {
        switch (kind) {
            case 1, 4 -> {
                var previousSize = size;
                var previousState = state;
                size = new Size(width, height);
                state = State.values()[value];
                if (previousSize != null && !previousSize.equals(size))
                    for (var fn : List.copyOf(resized.values())) fn.accept(previousSize, size);
                if (previousState != null && previousState != state)
                    for (var fn : List.copyOf(presented.values())) fn.accept(previousState, state);
                if (kind == 1) {
                    lifecycle = Lifecycle.OPEN;
                    for (var fn : List.copyOf(opened.values())) fn.run();
                }
            }
            case 2, 3 -> {
                if (decision != null) decision.ticket = 0;
                boolean wasOpen =
                        lifecycle == Lifecycle.OPEN || lifecycle == Lifecycle.CLOSE_PENDING;
                lifecycle = kind == 3 ? Lifecycle.FAILED : Lifecycle.CLOSED;
                if (wasOpen) for (var fn : List.copyOf(closed.values())) fn.run();
            }
            case 5 -> lifecycle = Lifecycle.CLOSE_PENDING;
            case 6 -> {
                decision = new CloseDecision(ticket);
                try {
                    for (var fn : List.copyOf(closing.values())) fn.accept(decision);
                } catch (Throwable error) {
                    decision.ticket = 0;
                    throw error;
                } finally {
                    decision.dispatching = false;
                    decision.finish();
                }
            }
            case 7 -> lifecycle = Lifecycle.OPEN;
            default -> throw new IllegalStateException("Unknown window event.");
        }
    }
}