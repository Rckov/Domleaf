"""Window-owned dialogs, desktop services and sequential file streams."""
import ctypes as c
from contextlib import contextmanager, nullcontext
from dataclasses import dataclass
from enum import IntEnum
from threading import Lock
from weakref import finalize
from . import _abi as a
from .operations import Error, ErrorCode, Operation, submit


class Capability(IntEnum):
    """A service or preference that the application can query for availability.

    Attributes:
        OPEN_FILE: Choose a single file.
        OPEN_FILES: Choose multiple files.
        OPEN_FOLDER: Choose a single folder.
        OPEN_FOLDERS: Choose multiple folders.
        SAVE_FILE: Choose a file destination.
        MESSAGE_DIALOG: Show a window-owned message.
        READ_STORAGE: Open a selected file for reading.
        WRITE_STORAGE: Open a selected file for writing.
        OPEN_URI: Launch a URI in its registered handler.
        OPEN_ITEM: Open a selected item with its registered handler.
        REVEAL_ITEM: Show an item in its file manager.
        CLIPBOARD_TEXT: Read or replace plain text on the clipboard.
        THEME: Read the platform color scheme.
        REDUCED_MOTION: Read the platform preference for reduced motion.
    """
    OPEN_FILE = 0
    OPEN_FILES = 1
    OPEN_FOLDER = 2
    OPEN_FOLDERS = 3
    SAVE_FILE = 4
    MESSAGE_DIALOG = 5
    READ_STORAGE = 6
    WRITE_STORAGE = 7
    OPEN_URI = 8
    OPEN_ITEM = 9
    REVEAL_ITEM = 10
    CLIPBOARD_TEXT = 11
    THEME = 12
    REDUCED_MOTION = 13


@dataclass(frozen=True)
class Capabilities:
    """Availability at query time. The platform can change before a subsequent operation.

    Attributes:
        available: Services reported available by the platform.
        can_disable_overwrite_confirmation: Whether the save picker can omit its overwrite prompt.
    """
    available: frozenset[Capability]
    can_disable_overwrite_confirmation: bool


class Theme(IntEnum):
    """Color scheme reported by the platform.

    Attributes:
        UNSPECIFIED: The platform supplied no known theme.
        LIGHT: The platform prefers a light color scheme.
        DARK: The platform prefers a dark color scheme.
    """
    UNSPECIFIED = 0
    LIGHT = 1
    DARK = 2


@dataclass(frozen=True)
class Preferences:
    """Platform preferences observed together.

    Attributes:
        theme: Color scheme reported by the platform.
        reduced_motion: True if reduced motion is requested, False if disabled, or None if unknown.
    """
    theme: Theme
    reduced_motion: bool | None

    @classmethod
    def _from(cls, value):
        return cls(Theme(value.theme), {1: False, 2: True}.get(value.motion))


class RevealResult(IntEnum):
    """Action accepted by the file manager.

    Attributes:
        SELECTION_REQUESTED: The file manager accepted a request to select the item.
        CONTAINER_OPENED: The file manager opened the containing folder.
    """
    SELECTION_REQUESTED = 1
    CONTAINER_OPENED = 2


class Buttons(IntEnum):
    """Button combinations supported by a message dialog.

    Attributes:
        OK: The OK button.
        OK_CANCEL: Offers OK and Cancel.
        YES_NO: Offers Yes and No.
        YES_NO_CANCEL: Offers Yes, No and Cancel.
    """
    OK = 1
    OK_CANCEL = 2
    YES_NO = 3
    YES_NO_CANCEL = 4


class Choice(IntEnum):
    """Choice returned by a message dialog.

    Attributes:
        OK: The OK button.
        CANCEL: The user chose Cancel or dismissed a dialog that permits cancellation.
        YES: The user chose Yes.
        NO: The user chose No.
    """
    OK = 1
    CANCEL = 2
    YES = 3
    NO = 4


class FileMode(IntEnum):
    """How to open a sequential file stream.

    Attributes:
        READ: Open an existing file for reading.
        CREATE_NEW: Creates a file and fails if it already exists.
        REPLACE: Creates a file or truncates the existing file.
        APPEND: Opens a file for writing at the end, creating it if needed.
    """
    READ = 0
    CREATE_NEW = 1
    REPLACE = 2
    APPEND = 3


@dataclass(frozen=True)
class FileFilter:
    """Extensions are written without dots. Selection filters describe the picker UI.

    Attributes:
        name: Label displayed for this file type.
        extensions: Filename extensions offered by this filter.
        mime_types: Media types used to select matching files.
    """
    name: str
    extensions: tuple[str, ...] = ()
    mime_types: tuple[str, ...] = ()


class _Resource(a.BorrowedOrRetained):
    def _retain(self, lib, handle, retain, release):
        retain(handle)
        self._lib = lib
        self._handle = handle
        self._retain_native = retain
        self._release_native = release
        self._lock = Lock()
        self._finalize = finalize(self, release, handle)

    @contextmanager
    def _borrow(self):
        with self._lock:
            if not self._handle:
                raise Error(ErrorCode.DISPOSED, "The resource is closed.")
            handle = self._handle
            self._retain_native(handle)
        try:
            yield handle
        finally:
            self._release_native(handle)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


class StorageItem(_Resource):
    """Retained picker grant. Close it when finished or use it as a context manager.

    Attributes:
        name: Display name supplied by the storage provider.
        uri: Provider address of the selected item.
        local_path: Path on the local filesystem, if available.
        is_folder: True for a selected folder.
    """
    @classmethod
    def _from_grant(cls, app, handle):
        self = object.__new__(cls)
        lib = app._lib
        self._retain(lib, handle, lib.storage_item_retain, lib.storage_item_release)
        self._app = app
        info = a.StorageItemInfo()
        lib.check(lib.storage_item_info(handle, c.byref(info)))
        self.name = a.text_of(info.name)
        self.uri = a.text_of(info.uri)
        self.local_path = a.text_of(info.local_path) or None
        self.is_folder = info.kind == 2
        return self

    def open(self, mode: FileMode = FileMode.READ) -> Operation["Stream"]:
        """Open on the UI thread. An accepted stream can outlive the application.

        Args:
            mode: How to open the file.

        Returns:
            Completes with a caller-owned sequential stream.
        """
        with self._borrow() as handle:
            return self._app._submit("storage_open", handle, FileMode(mode),
                                     decode=lambda p: Stream._from_stream(self._lib, p))

    def close(self):
        """Release the grant. Streams already opened have their own lifetime."""
        with self._lock:
            self._handle = None
            self._finalize()


class Stream(_Resource):
    """Engine-independent sequential file I/O. Closing requests cancellation of pending I/O."""
    @classmethod
    def _from_stream(cls, lib, handle):
        self = object.__new__(cls)
        self._retain(lib, handle, lib.stream_retain, lib.stream_release)
        self._closing = None
        return self

    def _io(self, kind, size=0, data=None, *, asynchronous=False):
        if kind == 2:
            if not isinstance(data, bytes):
                raise TypeError("Stream writes require bytes.")
            buffer = a.view(data)
            size = buffer.length
        else:
            buffer = None
        if not 0 <= size <= (1 << 63) - 1:
            raise ValueError("Invalid byte count.")
        with self._borrow() as handle:
            if asynchronous:
                def start(callbacks, out):
                    return self._lib.stream_submit(handle, kind, buffer.data if buffer else None,
                                                   size, callbacks, out)
                def decode(p):
                    if kind == 1:
                        return a.bytes_of(c.cast(p, a.ptr(a.StringView)).contents)
                return submit(self._lib, start, self._lib.stream_operation_cancel, decode, stream=self)
            read = (a.B * size)() if kind == 1 else None
            count = a.Size()
            self._lib.check(self._lib.stream_io(handle, kind, buffer.data if buffer else read,
                                                size, c.byref(count)))
            if kind == 1:
                return memoryview(read)[:count.value].tobytes()

    def read(self, size: int) -> bytes:
        """Read up to size bytes. An empty read for a positive size means EOF.

        Args:
            size: Maximum number of bytes to read.

        Returns:
            The bytes read, empty at end of stream for a positive size.
        """
        return self._io(1, size)

    def write(self, data: bytes):
        """Write all bytes before returning.

        Args:
            data: Bytes to write.
        """
        self._io(2, data=data)

    def flush(self):
        """Flush buffered writes."""
        self._io(3, 0)

    def read_async(self, size: int) -> Operation[bytes]:
        """Queue a cancelable read on this stream.

        Args:
            size: Maximum number of bytes to read.

        Returns:
            Completes with the bytes read, empty at end of stream for a positive size.
        """
        return self._io(1, size, asynchronous=True)

    def write_async(self, data: bytes) -> Operation[None]:
        """Queue a write. Native code copies the bytes before acceptance.

        Args:
            data: Bytes to write.

        Returns:
            Completes when all bytes have been written.
        """
        return self._io(2, data=data, asynchronous=True)

    def flush_async(self) -> Operation[None]:
        """Queue a flush after previously submitted work.

        Returns:
            Completes when pending writes have been flushed.
        """
        return self._io(3, 0, asynchronous=True)

    def close(self) -> Operation[None]:
        """Begin closing. The returned operation completes after pending I/O ends.

        Returns:
            Completes after pending I/O ends.
        """
        with self._lock:
            if self._closing is None:
                self._closing = submit(self._lib, lambda cb, _: self._lib.stream_close(
                    self._handle, c.byref(cb)))
                self._handle = None
                self._finalize()
            return self._closing


class Desktop:
    """Desktop actions submitted on the application thread. A successful launch means the system accepted the target. Cancellation cannot undo an accepted external launch."""
    def __init__(self, app):
        self._app = app

    def open_uri(self, uri: str) -> Operation[None]:
        """Asks the platform to open a URI with its registered handler. The URI must use HTTP, HTTPS or mailto.

        Args:
            uri: Absolute URI to pass to the platform.

        Returns:
            Completes when the platform accepts the launch request.
        """
        return self._app._submit("desktop_open_uri", a.view(uri))

    def open_item(self, item: StorageItem) -> Operation[None]:
        """Asks the platform to open the selected storage item.

        Args:
            item: Storage item to open or reveal.

        Returns:
            Completes when the platform accepts the request to open the item.
        """
        with item._borrow() as handle:
            return self._app._submit("desktop_open_item", handle)

    def reveal(self, item: StorageItem) -> Operation[RevealResult]:
        """Asks the file manager to show the selected storage item.

        Args:
            item: Storage item to open or reveal.

        Returns:
            Completes with the action accepted by the file manager.
        """
        with item._borrow() as handle:
            return self._app._submit("desktop_reveal", handle,
                                     decode=lambda p: RevealResult(c.cast(p, a.ptr(a.U))[0]))


class Clipboard:
    """Plain text on the system clipboard associated with an open window. A pending operation is canceled when the window closes or the event loop ends. Cancellation ends the wait with a typed reason."""
    def __init__(self, window):
        self._window = window

    def get_text(self) -> Operation[str | None]:
        """Reads plain text from the clipboard.

        Returns:
            Completes with the text, an empty string for empty text, or None if no text format is available.
        """
        return self._window._submit("clipboard_get_text", decode=lambda p:
            a.text_of(c.cast(p, a.ptr(a.StringView)).contents) if p else None)

    def set_text(self, text: str) -> Operation[None]:
        """Replaces the clipboard contents with plain text.

        Args:
            text: Plain text to place on the clipboard, including an empty string.

        Returns:
            Completes when the clipboard accepts the text.
        """
        return self._window._submit("clipboard_set_text", a.view(text))


class Dialogs:
    """Submit on the UI thread of the open owner. Requests share a FIFO queue per owner. Cancellation, owner closure and application shutdown cancel accepted requests."""
    def __init__(self, window):
        self._window = window

    def show_message(self, text: str, *, title="", buttons=Buttons.OK, default: Choice | None = None):
        """Queues a message on this owner's UI thread. Closing its owner or canceling the request cancels the operation. Clicking Cancel returns the Cancel choice.

        Args:
            title: Caption displayed by the platform.
            text: Text displayed by the message dialog.
            buttons: Buttons offered by the message dialog.
            default: Button selected by default.

        Returns:
            Completes with the choice made in the dialog.
        """
        options = a.MessageOptions(a.view(title), a.view(text), Buttons(buttons), Choice(default) if default else 0)
        return self._window._submit("show_message", c.byref(options),
                                    decode=lambda p: Choice(c.cast(p, a.ptr(a.U))[0]))

    def open_files(self, *, title="", multiple=False, folder=None, filters=()) -> Operation[list[StorageItem]]:
        """Opens the owner's file picker.

        Args:
            title: Caption displayed by the platform.
            folder: Preferred initial folder. The platform may choose another location.
            filters: Filters offered in the picker.
            multiple: Whether the user may select more than one item.

        Returns:
            Completes with the selected files, or an empty list on user dismissal. Close each returned item.
        """
        return self._pick(1, title, multiple, folder, filters)

    def open_folders(self, *, title="", multiple=False, folder=None) -> Operation[list[StorageItem]]:
        """Opens the owner's folder picker.

        Args:
            title: Caption displayed by the platform.
            folder: Preferred initial folder. The platform may choose another location.
            multiple: Whether the user may select more than one item.

        Returns:
            Completes with the selected folders, or an empty list on user dismissal. Close each returned item.
        """
        return self._pick(2, title, multiple, folder, ())

    def save_file(self, *, title="", folder=None, filters=(), filename="", extension="",
                  confirm_overwrite=True) -> Operation[StorageItem | None]:
        """Chooses a save destination. Selecting a file leaves its contents unchanged.

        Args:
            title: Caption displayed by the platform.
            folder: Preferred initial folder. The platform may choose another location.
            filters: Filters offered in the picker.
            filename: Initial filename offered for editing.
            extension: Preferred extension for the proposed filename.
            confirm_overwrite: Whether to ask before choosing an existing destination.

        Returns:
            Completes with the selected destination, or None on user dismissal. Close the returned item.
        """
        return self._pick(3, title, False, folder, filters, filename, extension, confirm_overwrite)

    def _pick(self, kind, title, multiple, folder, filters, filename="", extension="", overwrite=True):
        def views(strings):
            values = [a.view(s) for s in strings]
            return (a.StringView * len(values))(*values)

        def file_filter(f):
            extensions = views(f.extensions)
            mime_types = views(f.mime_types)
            return a.FileFilter(a.view(f.name), extensions, len(extensions), mime_types, len(mime_types))

        entries = [file_filter(f) for f in filters]
        native = (a.FileFilter * len(entries))(*entries)

        def decode(p):
            result = c.cast(p, a.ptr(a.StorageItems)).contents
            items = [StorageItem._from_grant(self._window._app, result.data[i]) for i in range(result.length)]
            return next(iter(items), None) if kind == 3 else items
        with folder._borrow() if folder else nullcontext(None) as handle:
            options = a.PickerOptions(kind, multiple, overwrite, a.view(title), a.view(filename),
                                      a.view(extension), handle, native, len(native))
            return self._window._submit("pick", c.byref(options), decode=decode)