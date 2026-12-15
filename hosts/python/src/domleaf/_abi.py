"""Windows x64 declarations from domleaf.h (ABI 8)."""
import ctypes as c
from pathlib import Path
from stat import S_ISREG
import sys
import sysconfig

P, U, B, ID, I, D, Size = c.c_void_p, c.c_uint32, c.c_uint8, c.c_uint64, c.c_int64, c.c_double, c.c_size_t
ptr = c.POINTER
callback = c.CFUNCTYPE


class BorrowedOrRetained:
    def __new__(cls, *args, **kwargs):
        raise TypeError(f"{cls.__name__} instances are supplied by Domleaf.")


class Bytes(c.Structure):
    _fields_ = [
        ("data", ptr(B)),
        ("length", Size),
    ]


class StringView(c.Structure):
    _fields_ = [
        ("data", ptr(B)),
        ("length", Size),
    ]


class Value(c.Structure):
    _fields_ = [
        ("kind", U),
        ("boolean", B),
        ("integer", I),
        ("number", D),
        ("text", StringView),
        ("object", ID),
    ]


class Attribute(c.Structure):
    _fields_ = [
        ("name", StringView),
        ("value", StringView),
    ]


class Nodes(c.Structure):
    _fields_ = [
        ("data", ptr(ID)),
        ("length", Size),
    ]


class Point(c.Structure):
    _fields_ = [
        ("x", D),
        ("y", D),
    ]


class Rect(c.Structure):
    _fields_ = [
        ("x", D),
        ("y", D),
        ("width", D),
        ("height", D),
    ]


class Event(c.Structure):
    _fields_ = [
        ("type", StringView),
        ("key", StringView),
        ("code", StringView),
        ("text", StringView),
        ("value", StringView),
        ("target", ID),
        ("current_target", ID),
        ("pointer_id", ID),
        ("modifiers", U),
        ("location", U),
        ("pointer_type", U),
        ("buttons", U),
        ("delta_mode", U),
        ("button", c.c_int32),
        ("client_x", D),
        ("client_y", D),
        ("page_x", D),
        ("page_y", D),
        ("screen_x", D),
        ("screen_y", D),
        ("offset_x", D),
        ("offset_y", D),
        ("delta_x", D),
        ("delta_y", D),
        ("pressure", D),
        ("tangential_pressure", D),
        ("tilt_x", D),
        ("tilt_y", D),
        ("twist", D),
        ("altitude", D),
        ("azimuth", D),
        ("cancelable", B),
        ("default_prevented", B),
        ("repeat", B),
        ("is_composing", B),
        ("is_primary", B),
    ]


class Diagnostic(c.Structure):
    _fields_ = [
        ("code", U),
        ("severity", U),
        ("message", StringView),
        ("resource_uri", StringView),
        ("component_uri", StringView),
        ("binding_expression", StringView),
        ("property_path", StringView),
        ("window_id", ID),
        ("operation_id", ID),
        ("native_error_code", I),
        ("has_native_error", B),
    ]


class HostCallbacks(c.Structure):
    _fields_ = [
        ("user_data", P),
        ("get_property", callback(B, P, ID, StringView, ptr(Value))),
        ("set_property", callback(B, P, ID, StringView, ptr(Value))),
        ("can_execute", callback(B, P, ID, ptr(Value), ptr(B))),
        ("execute", callback(B, P, ID, ptr(Value), ptr(Event), P)),
        ("convert", callback(B, P, StringView, ptr(Value), ptr(Value))),
        ("list_length", callback(B, P, ID, ptr(I))),
        ("list_item", callback(B, P, ID, ID, ptr(Value))),
        ("display", callback(B, P, ID, ptr(StringView))),
        ("equals", callback(B, P, ID, ID, ptr(B))),
        ("create_component", callback(B, P, StringView, ptr(Attribute), Size, ptr(Value))),
        ("retain", callback(None, P, ID)),
        ("release", callback(None, P, ID)),
        ("error_message", callback(None, P, ptr(StringView))),
        ("load_resource", callback(B, P, StringView, ptr(StringView), ptr(B))),
        ("report", callback(None, P, ptr(Diagnostic))),
        ("dispatch_posted", callback(None, P)),
        ("window_event", callback(None, P, ID, U, StringView, D, D, U, ID)),
    ]


class WindowOptions(c.Structure):
    _fields_ = [
        ("title", StringView),
        ("width", D),
        ("height", D),
        ("min_width", D),
        ("min_height", D),
        ("chrome", U),
        ("resizable", B),
        ("initial_state", B),
        ("owner", ID),
        ("icon_path", StringView),
    ]


class OperationResult(c.Structure):
    _fields_ = [
        ("outcome", U),
        ("reason", U),
        ("error", U),
        ("message", StringView),
        ("value", P),
        ("native_error", I),
        ("has_native_error", B),
    ]


Complete = callback(None, P, ID, ptr(OperationResult))
Release = callback(None, P)


class Completion(c.Structure):
    _fields_ = [
        ("context", P),
        ("complete", Complete),
        ("release", Release),
    ]


class Capabilities(c.Structure):
    _fields_ = [
        ("available", ID),
        ("can_disable_overwrite_confirmation", B),
    ]


class StorageItemInfo(c.Structure):
    _fields_ = [
        ("name", StringView),
        ("uri", StringView),
        ("local_path", StringView),
        ("kind", U),
    ]


class FileFilter(c.Structure):
    _fields_ = [
        ("name", StringView),
        ("extensions", ptr(StringView)),
        ("extension_count", Size),
        ("mime_types", ptr(StringView)),
        ("mime_count", Size),
    ]


class PickerOptions(c.Structure):
    _fields_ = [
        ("kind", U),
        ("multiple", B),
        ("overwrite", B),
        ("title", StringView),
        ("filename", StringView),
        ("extension", StringView),
        ("folder", P),
        ("filters", ptr(FileFilter)),
        ("filter_count", Size),
    ]


class StorageItems(c.Structure):
    _fields_ = [
        ("data", ptr(P)),
        ("length", Size),
    ]


class Preferences(c.Structure):
    _fields_ = [
        ("theme", U),
        ("motion", U),
    ]


class MessageOptions(c.Structure):
    _fields_ = [
        ("title", StringView),
        ("text", StringView),
        ("buttons", U),
        ("default_button", U),
    ]


Changed = callback(None, P, Preferences)


def view(data: bytes | str) -> StringView:
    if isinstance(data, str):
        data = str.encode(data, "utf-8")
    return StringView(c.cast(c.c_char_p(data), ptr(B)), bytes.__len__(data))


def bytes_of(value: StringView) -> bytes:
    return c.string_at(value.data, value.length) if value.length else b""


def text_of(value: StringView) -> str:
    return bytes_of(value).decode("utf-8")


def packaged_library() -> Path:
    """Resolve the native file relative to the installed SDK, never to the caller."""
    if sys.platform != "win32" or sysconfig.get_platform() != "win-amd64" or c.sizeof(P) != 8:
        raise OSError("The packaged Domleaf runtime requires a Windows x64 process.")
    origin = Path(getattr(__spec__, "origin", None) or "")
    hint = "Install the Domleaf wheel on a local disk or pass an explicit DLL path."
    if not origin.is_absolute() or origin.drive.startswith("\\\\"):
        raise FileNotFoundError(hint)
    try:
        module = origin.resolve(strict=True)
    except (FileNotFoundError, NotADirectoryError) as error:
        raise FileNotFoundError(hint) from error
    if module.drive.startswith("\\\\") or not S_ISREG(module.stat().st_mode):
        raise FileNotFoundError(hint)
    library = module.parent / "native" / "win-x64" / "Domleaf.dll"
    try:
        mode = library.stat().st_mode
    except FileNotFoundError as error:
        raise FileNotFoundError(f"No bundled runtime at {library}. {hint}") from error
    if not S_ISREG(mode):
        raise OSError(f"Expected a regular file at {library}")
    if library.resolve(strict=True) != library:
        raise OSError(f"The bundled runtime path is redirected: {library}")
    with library.open("rb") as stream:
        header = stream.read(64)
        if len(header) != 64 or header[:2] != b"MZ":
            raise OSError(f"Invalid PE header in {library}")
        offset = int.from_bytes(header[60:64], "little")
        if offset < 64 or offset > stream.seek(0, 2) - 6:
            raise OSError(f"Invalid PE offset in {library}")
        stream.seek(offset)
        image = stream.read(6)
        if image[:4] != b"PE\0\0":
            raise OSError(f"Invalid PE signature in {library}")
        if image[4:] != b"\x64\x86":
            raise OSError(f"Expected an AMD64 runtime at {library}")
    return library


class Library:
    def __init__(self, path):
        from .operations import Error, ErrorCode
        self.dll = c.CDLL(str(Path(path).resolve(strict=True)))
        abi = self.dll.domleaf_abi_version
        abi.argtypes, abi.restype = [], U
        if abi() != 8:
            raise Error(ErrorCode.ABI_MISMATCH, "Domleaf ABI 8 is required.")
        for name, result, args in (
            ("get_capabilities", U, [P, Completion, ptr(ID)]),
            ("dispatch", U, [P, Completion, ptr(ID)]),
            ("operation_cancel", U, [P, ID]),
            ("last_native_error", B, [ptr(I)]),
            ("last_error_message", Bytes, []),
            ("bytes_free", None, [Bytes]),
            ("new", U, [ptr(HostCallbacks), ptr(P)]),
            ("free", U, [P]),
            ("window_open", U, [P, StringView, ID, ptr(WindowOptions), ptr(ID)]),
            ("window_set_title", U, [P, ID, StringView]),
            ("window_resize", U, [P, ID, D, D]),
            ("window_set_state", U, [P, ID, U]),
            ("window_wait_open", U, [P, ID, Completion, ptr(ID)]),
            ("pick", U, [P, ID, ptr(PickerOptions), Completion, ptr(ID)]),
            ("storage_item_retain", None, [P]),
            ("storage_item_release", None, [P]),
            ("storage_item_info", U, [P, ptr(StorageItemInfo)]),
            ("desktop_open_uri", U, [P, StringView, Completion, ptr(ID)]),
            ("desktop_open_item", U, [P, P, Completion, ptr(ID)]),
            ("desktop_reveal", U, [P, P, Completion, ptr(ID)]),
            ("preferences_current", U, [P, ptr(Preferences)]),
            ("preferences_listen", U, [P, P, Changed]),
            ("storage_open", U, [P, P, U, Completion, ptr(ID)]),
            ("stream_retain", None, [P]),
            ("stream_release", None, [P]),
            ("stream_io", U, [P, U, ptr(B), Size, ptr(Size)]),
            ("stream_submit", U, [P, U, ptr(B), Size, Completion, ptr(P)]),
            ("stream_operation_cancel", None, [P]),
            ("stream_operation_id", ID, [P]),
            ("stream_operation_release", None, [P]),
            ("stream_close", U, [P, ptr(Completion)]),
            ("show_message", U, [P, ID, ptr(MessageOptions), Completion, ptr(ID)]),
            ("window_request_close", U, [P, ID, Completion, ptr(ID)]),
            ("request_exit", U, [P, Completion, ptr(ID)]),
            ("window_vote", U, [P, ID, ID, B]),
            ("clipboard_get_text", U, [P, ID, Completion, ptr(ID)]),
            ("clipboard_set_text", U, [P, ID, StringView, Completion, ptr(ID)]),
            ("run", U, [P]),
            ("quit", U, [P]),
            ("model_changed", U, [P, ID, StringView]),
            ("wake", U, [P]),
            ("window_update_dom", U, [P, ID, Completion, ptr(ID)]),
            ("nodes_free", None, [Nodes]),
            ("dom_query", U, [P, ID, StringView, B, ptr(Nodes)]),
            ("dom_parent", U, [P, ID, ptr(ID)]),
            ("dom_children", U, [P, ID, ptr(Nodes)]),
            ("dom_tag", U, [P, ID, ptr(Bytes)]),
            ("dom_get_text", U, [P, ID, ptr(Bytes)]),
            ("dom_set_text", U, [P, ID, StringView]),
            ("dom_get_attribute", U, [P, ID, StringView, ptr(Bytes), ptr(B)]),
            ("dom_set_attribute", U, [P, ID, StringView, StringView]),
            ("dom_remove_attribute", U, [P, ID, StringView]),
            ("dom_create_element", U, [P, StringView, ptr(ID)]),
            ("dom_create_text", U, [P, StringView, ptr(ID)]),
            ("dom_insert", U, [P, ID, ID, ID]),
            ("dom_remove", U, [P, ID]),
            ("dom_focus", U, [P, ID]),
            ("dom_rect", U, [P, ID, ptr(Rect)]),
            ("dom_scroll_position", U, [P, ID, ptr(Point)]),
            ("dom_scroll_to", U, [P, ID, D, D]),
            ("dom_scroll_into_view", U, [P, ID]),
        ):
            fn = getattr(self.dll, "domleaf_" + name)
            fn.argtypes, fn.restype = args, result
            setattr(self, name, fn)

    def try_wake(self, handle):
        from .operations import ErrorCode
        status = self.wake(handle)
        if status == ErrorCode.INVALID_STATE:
            return False
        self.check(status)
        return True

    def check(self, status):
        if status:
            from .operations import Error, ErrorCode
            message = self.last_error_message()
            try:
                native = I()
                present = self.last_native_error(c.byref(native))
                raise Error(ErrorCode(status), text_of(message), native.value if present else None)
            finally:
                self.bytes_free(message)