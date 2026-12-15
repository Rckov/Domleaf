"""The UI thread, application and its windows."""
import ctypes as c
from collections import deque
from enum import Enum, IntEnum
from importlib.resources import files
from threading import get_ident, RLock, Lock
from typing import Callable, TypeVar
from urllib.parse import quote
from . import _abi as a
from .binding import Host, _synchronous
from .dom import Document
from .operations import Error, ErrorCode, Operation, submit
from .services import Capabilities, Capability, Clipboard, Desktop, Dialogs, Preferences

T = TypeVar("T")


class WindowState(IntEnum):
    """Presentation of the native window.

    Attributes:
        NORMAL: Displays the window at its restored size.
        MINIMIZED: Minimizes the window.
        MAXIMIZED: Expands the window to the available work area.
    """
    NORMAL = 0
    MINIMIZED = 1
    MAXIMIZED = 2


class Lifecycle(Enum):
    """Lifecycle of a window handle on its application thread.

    Attributes:
        OPENING: The application accepted the request to create the window.
        OPEN: The native window has opened.
        CLOSE_PENDING: A close decision is outstanding.
        CLOSED: The window is closed or its creation was canceled.
        FAILED: The native window could not open.
    """
    OPENING = "opening"
    OPEN = "open"
    CLOSE_PENDING = "close_pending"
    CLOSED = "closed"
    FAILED = "failed"


def package_resources(package: str):
    """Load application-relative resources from an installed Python package."""
    root = files(package)
    def load(path):
        resource = root.joinpath(*path.split("/"))
        return resource.read_bytes() if resource.is_file() else None
    return load


class Dispatcher:
    """Runs work on the application's UI thread."""
    def __init__(self, app):
        self._app = app
        self._thread = get_ident()
        self._queue = deque()

    def check_access(self) -> bool:
        """Checks whether the caller is on the application's UI thread.

        Returns:
            True if the calling thread owns the application.
        """
        return get_ident() == self._thread

    def verify_access(self):
        """Checks that the caller is on the application's UI thread.

        Raises:
            Error: The calling thread is not the UI thread.
        """
        if not self.check_access():
            raise Error(ErrorCode.WRONG_THREAD, "This operation requires the UI thread.")

    def post(self, action: Callable[[], None]) -> bool:
        """Queues work from any thread. Accepted work still in the queue can be discarded at shutdown.

        Args:
            action: Work to run on the UI thread.

        Returns:
            True if the application accepted the callback, False if it is stopping.
        """
        with self._app._gate:
            if self._app._stopping or not self._app._lib.try_wake(self._app._handle):
                return False
            self._queue.append(action)
            return True

    def _drain(self):
        with self._app._gate:
            if not self._queue or self._app._stopping:
                return
            action = self._queue.popleft()
        action()

    def invoke(self, action: Callable[[], T]) -> Operation[T]:
        """Queues the callback on the UI thread. Its result or exception completes the operation. Cancellation does not interrupt user code that has started.

        Args:
            action: Function to invoke on the UI thread.

        Returns:
            Completes with the callback's result, or faults if the callback throws.
        """
        return self._app._submit("dispatch", any_thread=True, decode=lambda _: action())


class CloseDecision:
    """A window's pending close decision. A deferral keeps the decision open after the event handler returns."""
    def __init__(self, window, ticket):
        self._window, self._ticket = window, ticket
        self._pending = 1
        self._dispatching = True
        self._veto = False

    def veto(self):
        """Vetoes this close attempt on the UI thread."""
        self._window._app.dispatcher.verify_access()
        if not self._ticket:
            raise Error(ErrorCode.INVALID_STATE, "The decision has ended.")
        self._veto = True

    def defer(self) -> Callable[[], None]:
        """Acquire on the UI thread during the synchronous event. Call the returned function on any thread to complete the deferral once."""
        app = self._window._app
        app.dispatcher.verify_access()
        if not self._dispatching:
            raise Error(ErrorCode.INVALID_STATE, "The closing event has ended.")
        self._pending += 1
        lock = Lock()
        done = False
        def complete():
            nonlocal done
            with lock:
                if done:
                    return
                done = True
            with app._gate:
                if self._ticket and not app._stopping:
                    if app.dispatcher.check_access():
                        self._finish()
                    else:
                        app.dispatcher.post(self._finish)
        return complete

    def _finish(self):
        self._pending -= 1
        if self._pending == 0 and self._ticket:
            ticket, self._ticket = self._ticket, 0
            if not self._window._app._stopping:
                self._window._app._call("window_vote", self._window.id, ticket, not self._veto)


class Window:
    """A UI-thread handle to a window. Native size and state are absent before opening. Read-only snapshots remain available after closure.

    Attributes:
        opened: Raised after the native window opens.
        closed: Runs once after destruction of a window that successfully opened, including force shutdown.
        closing: Raised on the UI thread to collect the window's close decision.
        state_changed: Raised when the native presentation changes.
        size_changed: Raised when the client area changes size.
        dialogs: Dialogs owned by this window.
        clipboard: Access to the system's text clipboard on this window's UI thread.
    """
    def __init__(self, app, key, title, page, model, owner):
        self._app, self._id, self._title = app, key, title
        self._page, self._model, self._owner = page, model, owner
        self._lifecycle = Lifecycle.OPENING
        self._client_size = self._state = None
        self.opened, self.closed, self.closing = [], [], []
        self.size_changed, self.state_changed = [], []
        self._decision = None
        self.dialogs, self.clipboard = Dialogs(self), Clipboard(self)

    @property
    def page(self):
        """Resource address of the window's initial document."""
        return self._page

    @property
    def model(self):
        """Root model used by bindings in the page."""
        return self._model

    @property
    def owner(self):
        """Owning window, or None for an independent window."""
        return self._owner

    @property
    def lifecycle(self) -> Lifecycle:
        """The creation and closure state observed on the UI thread."""
        self._app.dispatcher.verify_access()
        return self._lifecycle

    @property
    def client_size(self):
        """Current client area in CSS pixels, or None before a native size is available."""
        self._app.dispatcher.verify_access()
        return self._client_size

    @property
    def state(self):
        """Observed native presentation, or None before the first snapshot."""
        self._app.dispatcher.verify_access()
        return self._state

    @property
    def id(self):
        """Identifier assigned to the window by its application."""
        self._app.dispatcher.verify_access()
        return self._id

    @property
    def title(self) -> str:
        """Caption displayed by the platform."""
        self._app.dispatcher.verify_access()
        return self._title

    @title.setter
    def title(self, title):
        self._app._call("window_set_title", self.id, a.view(title))
        self._title = title

    def resize(self, width: float, height: float):
        """Requests a new size in CSS pixels on the UI thread. client_size changes after OS confirmation.

        Args:
            width: Requested client width in CSS pixels.
            height: Requested client height in CSS pixels.
        """
        self._app._call("window_resize", self.id, width, height)

    def set_state(self, state: WindowState):
        """Requests a state transition on the UI thread. The observed state tracks the OS-confirmed value.

        Args:
            state: Requested presentation of the native window.
        """
        self._app._call("window_set_state", self.id, WindowState(state))

    def wait_for_open(self) -> Operation[None]:
        """Waits for native opening. This method can be called from another thread.

        Returns:
            Completes when the native window opens. Canceling the wait leaves the opening request in place.
        """
        return self._app._submit("window_wait_open", self._id, any_thread=True)

    def _submit(self, name, *args, **kwargs):
        return self._app._submit(name, self.id, *args, **kwargs)

    def request_close(self) -> Operation[bool]:
        """Requests closure on the UI thread. Concurrent requests share the decision. Forced shutdown cancels pending requests.

        Returns:
            Completes with True if closing commits, or False if an affected window vetoes it.
        """
        op = self._submit("window_request_close", decode=_boolean)
        if self._lifecycle == Lifecycle.OPENING:
            self._lifecycle = Lifecycle.CLOSED
        return op

    def update_dom(self, action: Callable[[Document], T]) -> Operation[T]:
        """Runs a function on the UI thread with access to the window's document. Copy any data needed after the callback returns.

        Args:
            action: Work to perform while the document is available.

        Returns:
            Completes with the callback's result, or faults if the callback throws.
        """
        def update(p):
            doc = Document._borrow(self._app._lib, p)
            try:
                return _synchronous(action(doc))
            finally:
                doc._handle = None
        return self._submit("window_update_dom", decode=update)

    def _event(self, kind, detail, width, height, value, ticket):
        if kind in (1, 4):
            old_size, old_state = self.client_size, self.state
            self._client_size, self._state = (width, height), WindowState(value)
            if old_size is not None and old_size != self.client_size:
                for fn in tuple(self.size_changed):
                    fn(old_size, self.client_size)
            if old_state is not None and old_state != self.state:
                for fn in tuple(self.state_changed):
                    fn(old_state, self.state)
            if kind == 1:
                self._lifecycle = Lifecycle.OPEN
                for fn in tuple(self.opened):
                    fn()
        elif kind == 5:
            self._lifecycle = Lifecycle.CLOSE_PENDING
        elif kind == 6:
            decision = self._decision = CloseDecision(self, ticket)
            try:
                for fn in tuple(self.closing):
                    fn(decision)
            except BaseException:
                decision._ticket = 0
                raise
            finally:
                decision._dispatching = False
                decision._finish()
        elif kind == 7:
            self._lifecycle = Lifecycle.OPEN
        else:
            self._app._windows.pop(self.id, None)
            if self._decision:
                self._decision._ticket = 0
            was_open = self.lifecycle in (Lifecycle.OPEN, Lifecycle.CLOSE_PENDING)
            self._lifecycle = Lifecycle.FAILED if kind == 3 else Lifecycle.CLOSED
            if was_open:
                for fn in tuple(self.closed):
                    fn()


def _boolean(p):
    return bool(c.cast(p, a.ptr(a.B))[0])


class Application:
    """The user interface of a process: its windows and its message loop. One engine per process. Create, run and close it on the same Windows STA thread.

    Attributes:
        resources: Provider for the application's pages and assets.
        diagnostics: Append a handler to receive Diagnostic snapshots.
        desktop: Access to the platform's URI and storage-item handlers.
        dispatcher: Schedules work on the application thread.
    """
    @classmethod
    def from_package(cls, resources: Callable[[str], bytes | None]) -> "Application":
        """Create an application using the Windows x64 runtime installed with the wheel.

        For source and ZIP installations, supply the DLL to Application(library, resources).
        """
        return cls(a.packaged_library(), resources)

    def __init__(self, library, resources: Callable[[str], bytes | None]):
        """Creates the application on the calling thread, which becomes its UI thread. The resource provider receives decoded application-relative paths.

        Args:
            library: Path to the Domleaf native library.
            resources: Provider for the application's pages and assets.
        """
        self._lib = a.Library(library)
        self.resources = resources
        self._gate = RLock()
        self.dispatcher = Dispatcher(self)
        self.desktop = Desktop(self)
        self.diagnostics, self._preferences_changed = [], {}
        self._components, self._converters, self._windows = {}, {}, {}
        self._stopping = self._running = self._ended = False
        self._transition = False
        self._failure = None
        self._host = Host(self)
        self._listener = a.Changed(self._changed)
        self._handle = a.P()
        status = c.windll.ole32.CoInitializeEx(None, 2)
        if status < 0:
            raise Error(ErrorCode.PLATFORM_FAILURE, "Cannot initialize the UI thread as STA.", status)
        try:
            self._lib.check(self._lib.new(c.byref(self._host.table), c.byref(self._handle)))
        except BaseException:
            c.windll.ole32.CoUninitialize()
            raise

    def __enter__(self):
        """Returns this application."""
        return self

    def __exit__(self, *exc):
        """Closes the application on its UI thread."""
        self.close()

    def _active(self):
        if not self._handle:
            raise Error(ErrorCode.DISPOSED, "Application closed.")
        if self._stopping:
            raise Error(ErrorCode.INVALID_STATE, "Application stopping.")

    def _call(self, name, *args):
        self.dispatcher.verify_access()
        self._active()
        self._lib.check(getattr(self._lib, name)(self._handle, *args))

    def _submit(self, name, *args, decode=lambda _: None, any_thread=False):
        if not any_thread:
            self.dispatcher.verify_access()
        def cancel(identifier):
            with self._gate:
                if self._handle and not self._stopping:
                    self._lib.check(self._lib.operation_cancel(self._handle, identifier))
        with self._gate:
            self._active()
            fn = getattr(self._lib, name)
            return submit(self._lib, lambda cb, out: fn(self._handle, *args, cb, out), cancel, decode)

    def register_component(self, tag: str, factory: Callable[[dict[str, str]], object]):
        """Registers a model factory for a component tag. Register each tag once on the UI thread before the message loop ends. Tag matching ignores case. The factory receives the initial attributes with lowercase names.

        Args:
            tag: Component tag used in markup.
            factory: Creates a model for the component instance.

        Raises:
            ValueError: The name is empty or already registered, or the supplied function is not callable.
        """
        self._register(self._components, tag.lower(), factory)

    def register_converter(self, name: str, convert: Callable):
        """Registers a converter that pages apply with {Value | name}; a name registers once. Call on the UI thread before the message loop ends.

        Args:
            name: Converter name used in markup.
            convert: Function that converts the bound value.

        Raises:
            ValueError: The name is empty or already registered, or the supplied function is not callable.
        """
        self._register(self._converters, name, convert)

    def _register(self, registry, name, fn):
        self.dispatcher.verify_access()
        self._active()
        if not name.strip() or not callable(fn) or name in registry:
            raise ValueError("Registration requires a new name and a callable.")
        registry[name] = fn

    def notify(self, obj, name: str = ""):
        """Notify from any thread that a property or collection has changed.

        Args:
            obj: Model whose bindings may have changed.
            name: Property name, or an empty string to invalidate the whole model.
        """
        with self._gate:
            self._active()
            key = id(obj)
            if key in self._host.objects:
                self._lib.check(self._lib.model_changed(self._handle, key, a.view(name)))

    def open_window(self, page: str, model=None, *, title="", width=960, height=640,
                    min_width=0, min_height=0, custom_chrome=False, resizable=True,
                    state=WindowState.NORMAL, owner: Window | None = None, icon_path="") -> Window:
        """Queues creation on the UI thread. wait_for_open observes native creation and reports resource or platform errors after submission.

        Args:
            page: Resource address of the window's initial document.
            model: Root model used by bindings in the page.
            title: Caption displayed by the platform.
            width: Requested client width in CSS pixels.
            height: Requested client height in CSS pixels.
            min_width: Minimum client width in CSS pixels.
            min_height: Minimum client height in CSS pixels.
            custom_chrome: Whether the page draws the frame and title bar.
            resizable: Whether the user can resize the window.
            state: Presentation requested when the window opens.
            owner: Owning window, or None for an independent window.
            icon_path: Local Windows .ico path, or an empty string for the application default.

        Returns:
            A handle to the pending window. Wait for opening before using its native state.
        """
        self.dispatcher.verify_access()
        self._active()
        if owner and owner._app is not self:
            raise ValueError("Window owner belongs to a different application.")
        options = a.WindowOptions(a.view(title), width, height, min_width, min_height, custom_chrome,
                                  resizable, WindowState(state), owner.id if owner else 0, a.view(icon_path))
        root = self._host.acquire(model) if model is not None else 0
        key = a.ID()
        try:
            self._call("window_open", a.view("memory:/" + quote(page)), root, c.byref(options), c.byref(key))
        except BaseException:
            if root:
                self._host.release(root)
            raise
        window = self._windows[key.value] = Window(self, key.value, title, page, model, owner)
        return window

    def capabilities(self) -> Operation[Capabilities]:
        """Queries currently available services on the UI thread. Cancellation or application shutdown cancels the operation. The snapshot describes this engine only.

        Returns:
            Completes with availability at the time of the query.
        """
        def decode(p):
            v = c.cast(p, a.ptr(a.Capabilities)).contents
            return Capabilities(frozenset(k for k in Capability if v.available & (1 << k)),
                                bool(v.can_disable_overwrite_confirmation))
        return self._submit("get_capabilities", decode=decode)

    @property
    def preferences(self) -> Preferences:
        """Read the theme and motion preferences on the UI thread."""
        v = a.Preferences()
        self._call("preferences_current", c.byref(v))
        return Preferences._from(v)

    def watch_preferences(self, handler: Callable[[Preferences], None]):
        """Subscribe on the UI thread. Call the returned function there to unsubscribe.

        Args:
            handler: Callback invoked for this subscription.

        Returns:
            A function that removes the subscription on the UI thread.
        """
        self.dispatcher.verify_access()
        self._active()
        if not callable(handler):
            raise TypeError("Expected a preferences callback.")
        token = object()
        if not self._preferences_changed:
            self._call("preferences_listen", None, self._listener)
        self._preferences_changed[token] = handler
        def remove():
            self.dispatcher.verify_access()
            if self._preferences_changed.pop(token, None) is not None:
                if not self._preferences_changed and not self._stopping:
                    self._call("preferences_listen", None, a.Changed())
        return remove

    def _changed(self, context, value):
        try:
            for fn in tuple(self._preferences_changed.values()):
                fn(Preferences._from(value))
        except BaseException as error:
            self._fail(error)

    def _report(self, diagnostic):
        for fn in tuple(self.diagnostics):
            fn(diagnostic)

    def _fail(self, error):
        if self._failure is None:
            self._failure = error
        if not self._stopping:
            self.quit()

    def request_exit(self) -> Operation[bool]:
        """Requests graceful exit on the UI thread. A veto returns False. Forced shutdown cancels the operation.

        Returns:
            Completes with True if the exit commits, or False if a window vetoes it.
        """
        return self._submit("request_exit", decode=_boolean)

    def quit(self):
        """Requests that the message loop end, closing all windows. Call on the UI thread before the loop ends; from another thread, use Dispatcher.post. This does not interrupt the current callback or release the application."""
        self.dispatcher.verify_access()
        with self._gate:
            self._active()
            self._stopping = self._transition = True
        try:
            self._lib.check(self._lib.quit(self._handle))
            if not self._running:
                self._finish_windows()
        finally:
            self._transition = False

    def _end(self):
        with self._gate:
            self._stopping = self._ended = True
        self._finish_windows()

    def _finish_windows(self):
        self.dispatcher._queue.clear()
        self._preferences_changed.clear()
        for window in tuple(self._windows.values()):
            try:
                window._event(2, "", 0, 0, 0, 0)
            except BaseException as error:
                self._fail(error)

    def run(self):
        """Runs until no windows or queued requests remain, quit is requested, or a failure ends the loop, then closes the windows still open."""
        self.dispatcher.verify_access()
        if self._transition or self._running or self._ended or not self._handle:
            raise Error(ErrorCode.INVALID_STATE, "Cannot enter the event loop.")
        self._running = True
        try:
            self._lib.check(self._lib.run(self._handle))
        finally:
            self._end()
            self._running = False
        if self._failure:
            raise self._failure

    def close(self):
        """Ends the message loop if it has not ended and releases the engine; call it on the UI thread before run begins or after it returns."""
        self.dispatcher.verify_access()
        if self._transition or self._running:
            raise Error(ErrorCode.INVALID_STATE, "The event loop is running.")
        with self._gate:
            if not self._handle:
                return
            self._stopping = True
            self._transition = True
        try:
            self._lib.check(self._lib.free(self._handle))
            self._handle = None
            c.windll.ole32.CoUninitialize()
            self._end()
        finally:
            self._transition = False
