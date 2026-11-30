"""Run with 64-bit Python on Windows, passing the path of the current Domleaf DLL."""
import ctypes as c
import os
import sys
import threading

P = c.c_void_p
U = c.c_uint32
ID = c.c_uint64
B = c.c_uint8


def check(condition, message):
    if not condition:
        raise AssertionError(message)


class View(c.Structure):
    _fields_ = [("data", P), ("length", c.c_size_t)]


class Result(c.Structure):
    _fields_ = [("outcome", U), ("reason", U), ("error", U), ("message", View), ("value", P),
                ("native_error", c.c_int64), ("has_native_error", c.c_uint8)]


class Capabilities(c.Structure):
    _fields_ = [("available", ID), ("can_disable_overwrite_confirmation", B)]


Complete = c.CFUNCTYPE(None, P, ID, c.POINTER(Result))
Release = c.CFUNCTYPE(None, P)


class Completion(c.Structure):
    _fields_ = [("context", P), ("complete", Complete), ("release", Release)]


class Host(c.Structure):
    _fields_ = [("user_data", P)] + [
        (name, c.CFUNCTYPE(result, P, *args)) for name, result, args in [
            ("get_property", B, (ID, View, P)), ("set_property", B, (ID, View, P)),
            ("can_execute", B, (ID, P, P)), ("execute", B, (ID, P, P, P)),
            ("convert", B, (View, P, P)), ("list_length", B, (ID, P)),
            ("list_item", B, (ID, ID, P)), ("display", B, (ID, P)),
            ("equals", B, (ID, ID, P)), ("create_component", B, (View, P, c.c_size_t, P)),
            ("retain", None, (ID,)), ("release", None, (ID,)), ("error_message", None, (P,)),
            ("load_resource", B, (View, P, P)), ("report", None, (P,)),
            ("dispatch_posted", None, ()), ("window_event", None, (ID, U, View, c.c_double, c.c_double, U, ID)),
        ]
    ]


def verify(path):
    dll = c.CDLL(os.path.abspath(path))
    dll.domleaf_abi_version.argtypes = []
    dll.domleaf_abi_version.restype = U
    if dll.domleaf_abi_version() != 8:
        raise RuntimeError("Expected Domleaf ABI 8")
    for name, args in {
        "domleaf_new": [c.POINTER(Host), c.POINTER(P)],
        "domleaf_get_capabilities": [P, Completion, c.POINTER(ID)],
        "domleaf_run": [P], "domleaf_free": [P],
    }.items():
        function = getattr(dll, name)
        function.argtypes = args
        function.restype = U
    check(c.sizeof(Result) == 56 and Result.value.offset == 32 and Result.native_error.offset == 40, "operation result layout")
    check(c.sizeof(Completion) == 24 and c.sizeof(Capabilities) == 16, "completion or capabilities layout")
    check(c.sizeof(Host) == 144, "host callback table layout")
    host = Host()
    for name, signature in Host._fields_[1:]:
        setattr(host, name, signature(lambda *args: os.abort()))
    events = []
    thread = threading.get_ident()

    @Complete
    def complete(context, operation, result):
        payload = result.contents
        available = c.cast(payload.value, c.POINTER(Capabilities)).contents.available if payload.value else None
        events.append((context, operation, payload.outcome, available, threading.get_ident()))

    @Release
    def release(context):
        events.append((context, "release", threading.get_ident()))

    callbacks = Completion(17, complete, release)
    engine, operation = P(), ID()
    check(dll.domleaf_new(c.byref(host), c.byref(engine)) == 0, "engine creation")
    try:
        check(dll.domleaf_get_capabilities(engine, callbacks, c.byref(operation)) == 0, "capability submission")
        check(operation.value and not events, "submission completed inline or returned no operation ID")
        check(dll.domleaf_run(engine) == 0, "engine run")
    finally:
        check(dll.domleaf_free(engine) == 0, "engine release")
    check(len(events) == 2, "terminal callback count")
    ctx, accepted, outcome, bits, callback_thread = events[0]
    check((ctx, accepted, outcome, callback_thread) == (17, operation.value, 1, thread), "completion context, operation, outcome or thread")
    check(bits is not None and events[1] == (17, "release", thread), "capabilities payload or release callback")
    print("PASS Python ABI8 operation ownership")


if __name__ == "__main__":
    ole = c.windll.ole32
    if ole.CoInitializeEx(None, 2) < 0:
        raise RuntimeError("Cannot initialize STA")
    try:
        verify(sys.argv[1])
    finally:
        ole.CoUninitialize()
