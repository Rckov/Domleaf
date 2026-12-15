package org.domleaf;

import static org.domleaf.Abi.*;

import java.io.IOException;
import java.lang.foreign.*;
import java.lang.invoke.*;
import java.net.URI;
import java.nio.file.Path;
import java.util.*;
import java.util.function.*;

/** The user interface of a process: its windows and its message loop. One engine per process. Create, run and close it on the same Windows platform thread. */
public final class Application implements AutoCloseable {
    /** Loads application-relative bytes. Null means missing and an empty array is a valid resource. */
    @FunctionalInterface
    public interface Resources {
        /**
         * Loads an application-relative resource.
         *
         * @param path Application-relative resource path.
         * @return Resource bytes, or null if the resource is absent.
         * @throws Exception If the resource cannot be loaded.
         */
        byte[] load(String path) throws Exception;
    }

    /** A subscription removable on the UI thread. */
    @FunctionalInterface
    public interface Subscription extends AutoCloseable {
        /** Stops subsequent notifications to this handler on the UI thread. */
        @Override
        void close();
    }

    final Abi lib;
    final Object gate = new Object();
    final Resources resources;
    final Arena arena;
    final Host host;
    private final Dispatcher dispatcher = new Dispatcher(this);
    private final Desktop desktop = new Desktop(this);
    private final Map<Long, Window> windows = new LinkedHashMap<>();
    private final Map<String, Function<Object, Object>> converters = new HashMap<>();
    private final Map<String, Function<Map<String, String>, Object>> components =
            new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
    private final Map<Object, Consumer<Diagnostic>> diagnostics = new LinkedHashMap<>();
    private final Map<Object, Consumer<Desktop.Preferences>> watchers = new LinkedHashMap<>();
    private final MethodHandle uninitialize;
    private final MemorySegment listener;
    MemorySegment engine = NIL;
    volatile boolean stopping;
    private boolean running, ended, transition;
    private Throwable failure;

    /**
     * Creates an application with the Windows x64 runtime from this SDK's Maven JAR.
     * The verified DLL stays in the user's local cache for later processes.
     * For standalone SDK archives use the constructor that accepts a DLL path.
     *
     * @param resources Provider for application pages and assets.
     * @return The application owned by the calling UI thread.
     * @throws IOException If the packaged library cannot be located or extracted.
     */
    public static Application fromPackage(Resources resources) throws IOException {
        Objects.requireNonNull(resources);
        return new Application(BundledRuntime.locate(), resources);
    }

    /**
     * Creates the application on the calling thread, which becomes its UI thread. Create, run and close it on the same Windows platform thread. The resource provider receives decoded application-relative paths.
     *
     * @param dll Path to the Domleaf native library.
     * @param resources Provider for the application's pages and assets.
     */
    public Application(Path dll, Resources resources) {
        if (Thread.currentThread().isVirtual())
            throw new IllegalStateException("A Windows UI needs a platform thread.");
        this.resources = Objects.requireNonNull(resources);
        lib = new Abi(dll);
        host = new Host(this);
        arena = Arena.ofConfined();
        MethodHandle releaseSta = null;
        try {
            var ole =
                    SymbolLookup.libraryLookup(
                            Path.of(System.getenv("SystemRoot"), "System32", "ole32.dll"), arena);
            var init =
                    LINK.downcallHandle(
                            ole.find("CoInitializeEx").orElseThrow(),
                            FunctionDescriptor.of(U, P, U));
            uninitialize =
                    LINK.downcallHandle(
                            ole.find("CoUninitialize").orElseThrow(), FunctionDescriptor.ofVoid());
            int hr = (int) invoke(init, NIL, 2);
            if (hr < 0)
                throw new DomleafException(
                        ErrorCode.PLATFORM_FAILURE, "Cannot initialize Windows STA.", (long) hr);
            releaseSta = uninitialize;
            var desc = FunctionDescriptor.ofVoid(P, PREFERENCES);
            listener =
                    stub(
                            MethodHandles.lookup()
                                    .findVirtual(
                                            Application.class,
                                            "preferenceChanged",
                                            desc.toMethodType())
                                    .bindTo(this),
                            desc,
                            arena);
            var out = arena.allocate(P);
            lib.checked("new", host.table(arena), out);
            engine = out.get(P, 0);
        } catch (Throwable error) {
            try {
                if (releaseSta != null) invoke(releaseSta);
            } catch (Throwable cleanup) {
                error.addSuppressed(cleanup);
            } finally {
                arena.close();
            }
            throw unchecked(error);
        }
    }

    /**
     * Read resources from a class loader without extracting files.
     *
     * @param loader Class loader containing the application resources.
     * @return Provider that reads application resources from the class loader.
     */
    public static Resources classpath(ClassLoader loader) {
        return name -> {
            try (var input = loader.getResourceAsStream(name)) {
                return input == null ? null : input.readAllBytes();
            }
        };
    }

    static RuntimeException unchecked(Throwable error) {
        if (error instanceof Error e) throw e;
        return error instanceof RuntimeException ex ? ex : new IllegalStateException(error);
    }

    void active() {
        if (engine.equals(NIL))
            throw new DomleafException(ErrorCode.DISPOSED, "Application closed.");
        if (stopping) throw new DomleafException(ErrorCode.INVALID_STATE, "Application stopping.");
    }

    void call(String fn, Object... args) {
        dispatcher.verifyAccess();
        active();
        var actual = new Object[args.length + 1];
        actual[0] = engine;
        System.arraycopy(args, 0, actual, 1, args.length);
        lib.checked(fn, actual);
    }

    <T> Operation<T> submit(
            boolean anyThread, String fn, Function<MemorySegment, T> decode, Object... args) {
        if (!anyThread) dispatcher.verifyAccess();
        synchronized (gate) {
            active();
            return Operation.start(
                    lib,
                    (cb, out) -> {
                        Object[] actual = new Object[args.length + 3];
                        actual[0] = engine;
                        System.arraycopy(args, 0, actual, 1, args.length);
                        actual[actual.length - 2] = cb;
                        actual[actual.length - 1] = out;
                        lib.checked(fn, actual);
                    },
                    decode,
                    id -> {
                        synchronized (gate) {
                            if (!stopping) lib.checked("operation_cancel", engine, id);
                        }
                    },
                    null);
        }
    }

    /** {@return the dispatcher for the application thread} */
    public Dispatcher dispatcher() {
        return dispatcher;
    }

    /** {@return the platform service for URI and storage-item handlers} */
    public Desktop desktop() {
        return desktop;
    }

    /**
     * Registers a converter that pages apply with {Value | name}; a name registers once. Call on the UI thread before the message loop ends.
     *
     * @param name Converter name used in markup.
     * @param convert Function that converts the bound value.
     */
    public void registerConverter(String name, Function<Object, Object> convert) {
        dispatcher.verifyAccess();
        active();
        if (name.isBlank() || converters.putIfAbsent(name, Objects.requireNonNull(convert)) != null)
            throw new IllegalArgumentException("Expected a new converter name.");
    }

    /**
     * Registers a model factory for a component tag. Register each tag once on the UI thread before the message loop ends. Tag matching ignores case. The factory receives a case-insensitive map of the initial attributes.
     *
     * @param tag Component tag used in markup.
     * @param factory Creates a model for the component instance.
     */
    public void registerComponent(String tag, Function<Map<String, String>, Object> factory) {
        dispatcher.verifyAccess();
        active();
        if (tag.isBlank() || components.putIfAbsent(tag, Objects.requireNonNull(factory)) != null)
            throw new IllegalArgumentException("Expected a new component tag.");
    }

    Object convert(String name, Object value) {
        var converter = converters.get(name);
        if (converter == null) throw new IllegalArgumentException("Unknown converter: " + name);
        return converter.apply(value);
    }

    Object component(String tag, Map<String, String> attrs) {
        var factory = components.get(tag);
        return factory == null ? null : factory.apply(attrs);
    }

    /**
     * Invalidate a bound property from any thread. An empty name covers all properties or collection items.
     *
     * @param obj Model whose bindings may have changed.
     * @param name Name of the property exposed to bindings.
     */
    public void changed(Object obj, String name) {
        Abi.platform(
                () -> {
                    synchronized (gate) {
                        active();
                        long id = host.id(obj);
                        if (id != 0)
                            try (var a = Arena.ofConfined()) {
                                lib.checked("model_changed", engine, id, view(a, name));
                            }
                    }
                    return null;
                });
    }

    /**
     * Queues creation on the UI thread. waitForOpen observes native creation and reports resource or platform errors after submission.
     *
     * @param page Resource address of the window's initial document.
     * @param model Root model used by bindings in the page.
     * @return A handle to the pending window. Wait for opening before using its native state.
     */
    public Window openWindow(String page, Object model) {
        return openWindow(page, model, new Window.Options());
    }

    /**
     * Queues creation on the UI thread. waitForOpen observes native creation and reports resource or platform errors after submission.
     *
     * @param options Settings for this request.
     * @param page Resource address of the window's initial document.
     * @param model Root model used by bindings in the page.
     * @return A handle to the pending window. Wait for opening before using its native state.
     */
    public Window openWindow(String page, Object model, Window.Options options) {
        dispatcher.verifyAccess();
        active();
        if (page == null || page.isBlank())
            throw new IllegalArgumentException("A window needs a resource path.");
        if (options.owner != null && options.owner.app != this)
            throw new IllegalArgumentException("Different owner application.");
        try (var a = Arena.ofConfined()) {
            var o = a.allocate(WINDOWOPTIONS);
            copy(o, 0, view(a, options.title));
            o.set(D, 16, options.width);
            o.set(D, 24, options.height);
            o.set(D, 32, options.minWidth);
            o.set(D, 40, options.minHeight);
            o.set(U, 48, options.customChrome ? 1 : 0);
            o.set(B, 52, (byte) (options.resizable ? 1 : 0));
            o.set(B, 53, (byte) options.state.ordinal());
            o.set(J, 56, options.owner == null ? 0 : options.owner.id());
            copy(o, 64, view(a, options.iconPath));
            var out = a.allocate(J);
            String uri;
            try {
                uri = new URI("memory", null, "/" + page, null).toASCIIString();
            } catch (java.net.URISyntaxException e) {
                throw new IllegalArgumentException(e);
            }
            long root = host.acquire(model);
            try {
                lib.checked("window_open", engine, view(a, uri), root, o, out);
            } catch (Throwable error) {
                if (root != 0) host.release(NIL, root);
                throw error;
            }
            var win = new Window(this, out.get(J, 0), page, model, options);
            windows.put(win.id(), win);
            return win;
        }
    }

    void windowEvent(long id, int kind, double width, double height, int state, long ticket) {
        var win = windows.get(id);
        if (kind == 2 || kind == 3) windows.remove(id);
        win.event(kind, width, height, state, ticket);
    }

    static <T> Subscription subscribe(Map<Object, T> handlers, T handler, Dispatcher dispatcher) {
        dispatcher.verifyAccess();
        var registration = new Object();
        handlers.put(registration, Objects.requireNonNull(handler));
        return () -> {
            dispatcher.verifyAccess();
            handlers.remove(registration);
        };
    }

    /**
     * Subscribe to diagnostics on the UI thread. The report includes the original exception for a failing Java callback.
     *
     * @param handler Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Subscription onDiagnostic(Consumer<Diagnostic> handler) {
        return subscribe(diagnostics, handler, dispatcher);
    }

    void report(Diagnostic diagnostic) {
        for (var handler : List.copyOf(diagnostics.values())) handler.accept(diagnostic);
    }

    /**
     * Queries currently available services on the UI thread. Cancellation or application shutdown cancels the operation. The snapshot describes this engine only.
     *
     * @return Completes with availability at the time of the query.
     */
    public Operation<Desktop.Capabilities> capabilities() {
        return submit(false, "get_capabilities", Desktop::capabilities);
    }

    /** {@return the latest theme and motion settings on the UI thread} */
    public Desktop.Preferences preferences() {
        try (var a = Arena.ofConfined()) {
            var out = a.allocate(PREFERENCES);
            call("preferences_current", out);
            return Desktop.preferences(out);
        }
    }

    /**
     * Subscribe on the UI thread. Close the subscription there to stop receiving changes.
     *
     * @param handler Callback invoked for this subscription.
     * @return A subscription that can be closed on the UI thread.
     */
    public Subscription onPreferencesChanged(Consumer<Desktop.Preferences> handler) {
        dispatcher.verifyAccess();
        active();
        Objects.requireNonNull(handler);
        if (watchers.isEmpty()) call("preferences_listen", NIL, listener);
        var sub = subscribe(watchers, handler, dispatcher);
        return () -> {
            dispatcher.verifyAccess();
            boolean had = !watchers.isEmpty();
            sub.close();
            if (had && watchers.isEmpty() && !stopping) call("preferences_listen", NIL, NIL);
        };
    }

    private void preferenceChanged(MemorySegment context, MemorySegment value) {
        try {
            for (var fn : List.copyOf(watchers.values())) fn.accept(Desktop.preferences(value));
        } catch (Throwable error) {
            try {
                fail(error);
            } catch (Throwable shutdownFailure) {
                failure = error;
            }
        }
    }

    /**
     * Requests graceful exit on the UI thread. A veto returns false. Forced shutdown cancels the operation.
     *
     * @return Completes with true if the exit commits, or false if a window vetoes it.
     */
    public Operation<Boolean> requestExit() {
        return submit(false, "request_exit", p -> p.reinterpret(1).get(B, 0) != 0);
    }

    void fail(Throwable error) {
        if (failure == null) failure = error;
        if (!stopping) quit();
    }

    private void finishWindows() {
        dispatcher.stop();
        watchers.clear();
        for (var win : List.copyOf(windows.values())) {
            try {
                win.event(2, 0, 0, 0, 0);
            } catch (Throwable error) {
                if (failure == null) failure = error;
            }
        }
        windows.clear();
    }

    /** Requests that the message loop end, closing all windows. Call on the UI thread before the loop ends; from another thread, use Dispatcher.post. This does not interrupt the current callback or release the application. */
    public void quit() {
        dispatcher.verifyAccess();
        synchronized (gate) {
            active();
            stopping = transition = true;
        }
        try {
            lib.checked("quit", engine);
            if (!running) finishWindows();
        } finally {
            transition = false;
        }
    }

    /** Runs until no windows or queued requests remain, quit is requested, or a failure ends the loop, then closes the windows still open. */
    public void run() {
        dispatcher.verifyAccess();
        if (running || ended || transition || engine.equals(NIL))
            throw new DomleafException(ErrorCode.INVALID_STATE, "Cannot enter the event loop.");
        running = true;
        try {
            lib.checked("run", engine);
        } finally {
            synchronized (gate) {
                stopping = ended = true;
            }
            finishWindows();
            running = false;
        }
        if (failure != null) throw unchecked(failure);
    }

    /** Ends the message loop if it has not ended and releases the engine; call it on the UI thread before run begins or after it returns. */
    @Override
    public void close() {
        dispatcher.verifyAccess();
        if (running || transition)
            throw new DomleafException(ErrorCode.INVALID_STATE, "Application is busy.");
        synchronized (gate) {
            if (engine.equals(NIL)) return;
            stopping = transition = true;
        }
        try {
            lib.checked("free", engine);
            engine = NIL;
            finishWindows();
            host.clear();
            invoke(uninitialize);
            arena.close();
        } finally {
            transition = false;
        }
    }
}