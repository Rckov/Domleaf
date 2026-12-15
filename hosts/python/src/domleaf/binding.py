"""Python objects, commands and sequences used by bound views."""
import sys
from typing import Callable, Union, get_args, get_origin
from inspect import get_annotations, getattr_static, isawaitable, iscoroutine, signature
from math import isfinite, isnan
from string import whitespace
from re import fullmatch
from enum import IntEnum, IntFlag
from collections.abc import MutableSequence, Sequence
from dataclasses import dataclass
from types import MethodType, UnionType
from urllib.parse import urlsplit, unquote
from . import _abi as a
from .dom import Document, Node

if sys.version_info >= (3, 14):
    from annotationlib import Format
    from functools import partial

    # Deferred annotations may refer to other models unavailable at runtime.
    _annotations = partial(get_annotations, format=Format.FORWARDREF)
    _signature = partial(signature, annotation_format=Format.FORWARDREF)
else:
    _annotations = get_annotations
    _signature = signature


class Model:
    """Assignments to public properties notify views while this model is bound."""
    def notify(self, name: str = "") -> None:
        """Invalidate a computed property, or the whole object when name is empty.

        Args:
            name: Property name, or an empty string to invalidate the whole model.
        """
        app = getattr(self, "_domleaf_app", None)
        if app:
            app.notify(self, name)

    def __setattr__(self, name, value):
        super().__setattr__(name, value)
        if not name.startswith("_"):
            self.notify(name)


class ObservableList(Model, MutableSequence):
    """A mutable sequence that invalidates bound collections after edits."""
    def __init__(self, values=()):
        """Creates a mutable sequence from the initial elements.

        Args:
            values: Initial elements in iteration order.
        """
        self._items = list(values)

    def __len__(self):
        """Number of elements."""
        return len(self._items)

    def __getitem__(self, index):
        """Read an element or a slice."""
        return self._items[index]

    def __setitem__(self, index, value):
        """Replace an element or slice and notify bound views."""
        self._items[index] = value
        self.notify()

    def __delitem__(self, index):
        """Remove an element or slice and notify bound views."""
        del self._items[index]
        self.notify()

    def insert(self, index, value):
        """Insert a value before the specified index and notify bound views.

        Args:
            index: Index before which to insert the value.
            value: Value to insert.
        """
        self._items.insert(index, value)
        self.notify()


@dataclass
class Command(Model):
    """Execute with (parameter, event). Notify the command when its predicate changes.

    Attributes:
        execute: Called with the command parameter and the current event, if available.
        can_execute: Return whether the command accepts this parameter. Defaults to allowing execution.
    """
    execute: Callable[[object, "Event | None"], None]
    can_execute: Callable[[object], bool] = lambda value: True


class EventModifiers(IntFlag):
    """Modifier keys and lock states recorded for the event.

    Attributes:
        SHIFT: The Shift key is active.
        CONTROL: The Control key is active.
        ALT: The Alt key is active.
        META: The platform Meta key is active.
        CAPS_LOCK: Caps Lock is on.
        NUM_LOCK: Num Lock is on.
        ALT_GRAPH: The Alt Graph modifier is active.
    """
    SHIFT = 1
    CONTROL = 2
    ALT = 4
    META = 8
    CAPS_LOCK = 16
    NUM_LOCK = 32
    ALT_GRAPH = 64


class PointerType(IntEnum):
    """Device category reported for a pointer event.

    Attributes:
        NONE: No value is set.
        MOUSE: Input from a mouse.
        PEN: Input from a pen.
        TOUCH: Input from a touch surface.
    """
    NONE = 0
    MOUSE = 1
    PEN = 2
    TOUCH = 3


class ScrollDeltaMode(IntEnum):
    """Units for wheel deltas.

    Attributes:
        PIXELS: Wheel deltas are measured in pixels.
        LINES: Wheel deltas are measured in lines.
    """
    PIXELS = 0
    LINES = 1


class Event(a.BorrowedOrRetained):
    """A copied event snapshot. Document and nodes are usable only on the UI thread during the handler. Coordinates are CSS pixels; unrelated fields are empty or zero.

    Attributes:
        type: DOM event name.
        key: Logical key value.
        code: Physical key code.
        text: Text supplied by the input event.
        value: Value reported by the event.
        target: Original event target, if present.
        current_target: Node whose handler is running, if present.
        pointer_id: Identifier of the pointer that produced the event.
        modifiers: Modifier and lock states at dispatch.
        location: Keyboard location, distinguishing left, right and keypad keys where available.
        pointer_type: Device category reported for a pointer event.
        buttons: Bit mask of pressed pointer buttons.
        delta_mode: Units used for wheel deltas.
        button: Button associated with this event.
        client_x: Horizontal pointer coordinate in CSS pixels relative to the viewport.
        client_y: Vertical pointer coordinate in CSS pixels relative to the viewport.
        page_x: Horizontal pointer coordinate in CSS pixels relative to the page.
        page_y: Vertical pointer coordinate in CSS pixels relative to the page.
        screen_x: Horizontal pointer coordinate in CSS pixels relative to the screen.
        screen_y: Vertical pointer coordinate in CSS pixels relative to the screen.
        offset_x: Horizontal pointer coordinate in CSS pixels relative to the target.
        offset_y: Vertical pointer coordinate in CSS pixels relative to the target.
        delta_x: Horizontal wheel movement in the units given by delta_mode.
        delta_y: Vertical wheel movement in the units given by delta_mode.
        pressure: Normalized pointer pressure.
        tangential_pressure: Normalized tangential pointer pressure.
        tilt_x: Pen tilt about the horizontal axis in degrees.
        tilt_y: Pen tilt about the vertical axis in degrees.
        twist: Rotation about the pen axis in degrees.
        altitude: Pen altitude angle in radians.
        azimuth: Pen azimuth angle in radians.
        cancelable: Whether a handler can suppress the default action.
        default_prevented: Whether the default action has been suppressed.
        repeat: Whether this key event is a repeat.
        is_composing: Whether the event occurred during text composition.
        is_primary: Whether this is the primary pointer for its device type.
        document: Document available for the duration of the handler.
    """
    @classmethod
    def _snapshot(cls, document, native):
        self = object.__new__(cls)
        self.document = document
        for name, kind in a.Event._fields_:
            value = getattr(native, name)
            if kind is a.StringView:
                value = a.text_of(value)
            elif name in ("target", "current_target"):
                value = Node._borrow(document, value) if value else None
            elif kind is a.B:
                value = bool(value)
            setattr(self, name, value)
        self.modifiers = EventModifiers(self.modifiers)
        self.pointer_type = PointerType(self.pointer_type)
        self.delta_mode = ScrollDeltaMode(self.delta_mode)
        return self

    def prevent_default(self):
        """Prevents a cancelable event's default action. Has no effect for noncancelable events.

        Raises:
            Error: The handler has returned or this is not the UI thread.
        """
        self.document._verify_access()
        if self.cancelable:
            self.default_prevented = True


class DiagnosticCode(IntEnum):
    """Category assigned to a diagnostic.

    Attributes:
        INVALID_MARKUP: The document contains invalid markup.
        MISSING_PROPERTY: A binding names a property that the model does not expose.
        BINDING_READ_FAILED: Reading a bound value failed.
        BINDING_WRITE_FAILED: Writing a bound value failed.
        CONVERSION_FAILED: Converting a bound value failed.
        RESOURCE_MISSING: The requested resource was absent.
        RESOURCE_FAILED: The resource provider reported an error.
        COMMAND_FAILED: A command failed during evaluation or execution.
        PLATFORM_UNAVAILABLE: The requested platform service is unavailable.
        PLATFORM_FAILED: The platform service reported a failure.
        INVALID_OPERATION: The operation is invalid in the current context.
        WRONG_THREAD: The caller used a thread-affine operation from another thread.
        INTERNAL_FAILURE: The engine encountered an internal error.
    """
    INVALID_MARKUP = 1
    MISSING_PROPERTY = 2
    BINDING_READ_FAILED = 3
    BINDING_WRITE_FAILED = 4
    CONVERSION_FAILED = 5
    RESOURCE_MISSING = 6
    RESOURCE_FAILED = 7
    COMMAND_FAILED = 8
    PLATFORM_UNAVAILABLE = 9
    PLATFORM_FAILED = 10
    INVALID_OPERATION = 11
    WRONG_THREAD = 12
    INTERNAL_FAILURE = 13


class Severity(IntEnum):
    """Importance assigned to a diagnostic.

    Attributes:
        INFORMATION: An informational message.
        WARNING: A condition that may require attention.
        ERROR: An operation failed.
    """
    INFORMATION = 1
    WARNING = 2
    ERROR = 3


@dataclass(frozen=True)
class Diagnostic:
    """An owned diagnostic snapshot. The exception field preserves host exception details when available.

    Attributes:
        code: Category of the reported condition.
        severity: Importance of the diagnostic.
        message: Human-readable description.
        resource_uri: Address of the resource being processed, if known.
        component_uri: Address of the component definition, if known.
        binding_expression: Markup expression associated with the diagnostic, if known.
        property_path: Model property involved, if known.
        window_id: Associated window identifier, if known.
        operation_id: Associated operation identifier, if known.
        native_error: Platform error number, if supplied.
        exception: Original Python exception, when available.
    """
    code: DiagnosticCode
    severity: Severity
    message: str
    resource_uri: str | None = None
    component_uri: str | None = None
    binding_expression: str | None = None
    property_path: str | None = None
    window_id: int | None = None
    operation_id: int | None = None
    native_error: int | None = None
    exception: BaseException | None = None


def _synchronous(value):
    if isawaitable(value):
        if iscoroutine(value):
            value.close()
        raise TypeError("DOM and command callbacks must finish synchronously.")
    return value


def _property_type(obj, name):
    field = getattr_static(obj, name)
    if isinstance(field, property):
        if field.fset is None:
            raise AttributeError(f"{name} is read-only.")
        parameter = tuple(_signature(field.fset).parameters.values())[1]
        if parameter.annotation is parameter.empty and field.fget is not None:
            return _signature(field.fget).return_annotation
        return parameter.annotation
    for cls in type(obj).__mro__:
        annotations = _annotations(cls)
        if name in annotations:
            return annotations[name]
    return type(field)


def _property_value(obj, name, value):
    target = _property_type(obj, name)
    if isinstance(target, str):
        annotation = "".join(target.split())
        if len(annotation) >= 2 and annotation[0] in "'\"" and annotation[0] == annotation[-1]:
            annotation = annotation[1:-1]
        annotation = annotation.removeprefix("typing.")
        for kind in (bool, int, float, str):
            scalar = kind.__name__
            if annotation == scalar:
                target = kind
                break
            if annotation in (f"{scalar}|None", f"None|{scalar}", f"Optional[{scalar}]",
                              f"Union[{scalar},None]", f"Union[None,{scalar}]"):
                target = kind | None
                break
    if get_origin(target) in (Union, UnionType):
        members = get_args(target)
        if len(members) == 2 and type(None) in members:
            if value is None:
                return None
            target = next(member for member in members if member is not type(None))
    if target is bool:
        if isinstance(value, str):
            token = value.strip(whitespace).lower()
            if token in ("true", "false"):
                return token == "true"
        if not isinstance(value, bool):
            raise ValueError("Expected a boolean.")
    elif target is int:
        if isinstance(value, str) and fullmatch(r"[+-]?[0-9]+", value.strip(whitespace)):
            value = int(value, 10)
        elif isinstance(value, float) and value.is_integer():
            value = int(value)
        if type(value) is not int or not -(2**63) <= value < 2**63:
            raise ValueError("Expected a signed 64-bit integer.")
    elif target is float:
        if isinstance(value, bool) or not isinstance(value, (int, float, str)):
            raise ValueError("Expected a floating-point number.")
        if not isinstance(value, str):
            return float(value)
        token = value.strip(whitespace)
        if token.lower() in ("nan", "infinity", "+infinity", "-infinity"):
            return float(token)
        if not fullmatch(r"[0-9eE.+-]+", token):
            raise ValueError("Expected a floating-point number.")
        number = float(token)
        if not isfinite(number):
            raise ValueError("Floating-point value out of range.")
        return number
    elif target is str and value is not None:
        if isinstance(value, float):
            if isnan(value):
                return "NaN"
            if not isfinite(value):
                return "Infinity" if value > 0 else "-Infinity"
            mantissa, separator, exponent = format(value, ".17g").partition("e")
            return f"{mantissa}e{int(exponent)}" if separator else mantissa
        if isinstance(value, bool):
            return str(value).lower()
        if not isinstance(value, (int, str)):
            raise ValueError("Expected a scalar value.")
        return str(value)
    return value


class Host:
    def __init__(self, app):
        self.app = app
        self.objects = {}
        self.methods = {}
        self.message = ""
        self.buffer = None
        self.table = a.HostCallbacks()
        for name, signature in self.table._fields_[1:]:
            fn = getattr(self, name)
            setattr(self.table, name, signature(self._guard(name, fn, signature._restype_)))

    def _guard(self, name, fn, status):
        def invoke(context, *args):
            self.buffer = None
            try:
                fn(*args)
                return 1 if status else None
            except BaseException as error:
                if status:
                    try:
                        self.message = str(error).encode("utf-8", "replace").decode("utf-8")
                    except BaseException:
                        self.message = "Host callback failed."
                    codes = {"set_property": DiagnosticCode.BINDING_WRITE_FAILED,
                             "convert": DiagnosticCode.CONVERSION_FAILED,
                             "display": DiagnosticCode.CONVERSION_FAILED,
                             "load_resource": DiagnosticCode.RESOURCE_FAILED,
                             "execute": DiagnosticCode.COMMAND_FAILED,
                             "can_execute": DiagnosticCode.COMMAND_FAILED}
                    try:
                        path = a.text_of(args[1]) if name in ("get_property", "set_property") else None
                        code = codes.get(name, DiagnosticCode.BINDING_READ_FAILED)
                        if name == "get_property" and isinstance(error, AttributeError):
                            obj = self.objects[args[0]][0]
                            missing = object()
                            if path.startswith("_") or getattr_static(obj, path, missing) is missing:
                                code = DiagnosticCode.MISSING_PROPERTY
                        uri = a.text_of(args[0]) if name == "load_resource" else None
                        if name == "execute":
                            self.app._fail(error)
                        self.app._report(Diagnostic(code, Severity.ERROR, self.message, resource_uri=uri,
                                                    property_path=path, exception=error))
                    except BaseException as nested:
                        self.app._fail(nested)
                    return 0
                self.app._fail(error)
        return invoke

    def acquire(self, obj):
        if isinstance(obj, MethodType):
            key = (id(obj.__self__), obj.__func__)
            obj = self.methods.setdefault(key, obj)
        key = id(obj)
        if key not in self.objects:
            if isinstance(obj, Model):
                object.__setattr__(obj, "_domleaf_app", self.app)
            self.objects[key] = [obj, 0]
        self.retain(key)
        return key

    def retain(self, key):
        self.objects[key][1] += 1

    def release(self, key):
        entry = self.objects[key]
        entry[1] -= 1
        if not entry[1]:
            obj = self.objects.pop(key)[0]
            if isinstance(obj, Model):
                object.__setattr__(obj, "_domleaf_app", None)
            if isinstance(obj, MethodType):
                del self.methods[id(obj.__self__), obj.__func__]

    def _pin(self, value):
        self.buffer = a.view(value)
        return self.buffer

    def _write(self, out, val):
        if val is None:
            result = a.Value()
        elif isinstance(val, bool):
            result = a.Value(kind=1, boolean=val)
        elif isinstance(val, int):
            if not -(2**63) <= val < 2**63:
                raise OverflowError("Binding integer exceeds signed 64-bit range.")
            result = a.Value(kind=2, integer=val)
        elif isinstance(val, float):
            result = a.Value(kind=3, number=val)
        elif isinstance(val, str):
            result = a.Value(kind=4, text=self._pin(val))
        else:
            result = a.Value(kind=5, object=self.acquire(val))
        out[0] = result

    def _read(self, p):
        if not p:
            return None
        v = p.contents
        if v.kind == 4:
            return a.text_of(v.text)
        if v.kind == 5:
            return self.objects[v.object][0]
        return (None, bool(v.boolean), v.integer, v.number)[v.kind]

    def get_property(self, key, name, out):
        name = a.text_of(name)
        if name.startswith("_"):
            raise AttributeError(name)
        self._write(out, getattr(self.objects[key][0], name))

    def set_property(self, key, name, value):
        obj, name = self.objects[key][0], a.text_of(name)
        if name.startswith("_"):
            raise AttributeError(name)
        setattr(obj, name, _property_value(obj, name, self._read(value)))

    def can_execute(self, key, param, out):
        cmd = self.objects[key][0]
        out[0] = cmd.can_execute(self._read(param)) if isinstance(cmd, Command) else callable(cmd)

    def execute(self, key, param, event, handle):
        cmd = self.objects[key][0]
        value = self._read(param)
        if isinstance(cmd, Command):
            doc = Document._borrow(self.app._lib, handle)
            snapshot = None
            try:
                snapshot = Event._snapshot(doc, event.contents) if event else None
                _synchronous(cmd.execute(value, snapshot))
            finally:
                doc._handle = None
                if snapshot and snapshot.cancelable:
                    event.contents.default_prevented = snapshot.default_prevented
        else:
            _synchronous(cmd(value))

    def convert(self, name, value, out):
        self._write(out, self.app._converters[a.text_of(name)](self._read(value)))

    def list_length(self, key, out):
        obj = self.objects[key][0]
        out[0] = len(obj) if isinstance(obj, Sequence) else -1

    def list_item(self, key, index, out):
        self._write(out, self.objects[key][0][index])

    def display(self, key, out):
        out[0] = self._pin(str(self.objects[key][0]))

    def equals(self, left, right, out):
        out[0] = self.objects[left][0] == self.objects[right][0]

    def create_component(self, tag, attrs, count, out):
        factory = self.app._components.get(a.text_of(tag).lower())
        values = {}
        for i in range(count):
            attribute = attrs[i]
            values[a.text_of(attribute.name).lower()] = a.text_of(attribute.value)
        self._write(out, factory(values) if factory else None)

    def error_message(self, out):
        out[0] = self._pin(self.message)

    def load_resource(self, uri, out, found):
        url = urlsplit(a.text_of(uri))
        if url.scheme != "memory" or url.netloc:
            raise ValueError("Expected an application resource URI.")
        path = unquote(url.path.lstrip("/"))
        if any(part in ("", ".", "..") or "\\" in part or ":" in part for part in path.split("/")):
            raise ValueError("Invalid resource path.")
        data = self.app.resources(path)
        found[0] = data is not None
        if data is not None:
            out[0] = self._pin(data)

    def report(self, p):
        v = p.contents
        self.app._report(Diagnostic(DiagnosticCode(v.code), Severity(v.severity), a.text_of(v.message),
            *(a.text_of(getattr(v, name)) or None for name in
              ("resource_uri", "component_uri", "binding_expression", "property_path")),
            v.window_id or None, v.operation_id or None, v.native_error_code if v.has_native_error else None))

    def dispatch_posted(self):
        self.app.dispatcher._drain()

    def window_event(self, key, kind, detail, width, height, state, ticket):
        self.app._windows[key]._event(kind, a.text_of(detail), width, height, state, ticket)
