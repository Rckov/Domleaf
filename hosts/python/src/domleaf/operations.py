"""Accepted operations, failures and cancellation."""
import ctypes as c
import logging
from functools import partial
from concurrent.futures import Future, CancelledError
from enum import IntEnum
from threading import RLock
from typing import Callable, Generic, TypeVar

from . import _abi as abi

T = TypeVar("T")


class ErrorCode(IntEnum):
    """Identifies an SDK failure independently of the platform's native error number.

    Attributes:
        INVALID_ARGUMENT: An argument is outside the operation's contract.
        WRONG_THREAD: The caller used a thread-affine operation from another thread.
        INVALID_STATE: The operation is unavailable in the current state.
        DISPOSED: The resource has been released.
        UNSUPPORTED: The requested operation is unavailable.
        UNSUPPORTED_OPTION: The platform cannot honor a requested option.
        ACCESS_DENIED: The provider denied access.
        NOT_FOUND: The requested resource does not exist.
        ALREADY_EXISTS: The operation required a new item, but an item already exists.
        IO_FAILURE: A stream or storage operation failed.
        PLATFORM_FAILURE: A platform call failed.
        ABI_MISMATCH: The loaded native library implements an incompatible ABI.
        INTERNAL_FAILURE: The engine encountered an internal error.
    """
    INVALID_ARGUMENT = 1
    WRONG_THREAD = 2
    INVALID_STATE = 3
    DISPOSED = 4
    UNSUPPORTED = 5
    UNSUPPORTED_OPTION = 6
    ACCESS_DENIED = 7
    NOT_FOUND = 8
    ALREADY_EXISTS = 9
    IO_FAILURE = 10
    PLATFORM_FAILURE = 11
    ABI_MISMATCH = 12
    INTERNAL_FAILURE = 13


class Error(Exception):
    """The engine refused or failed a call.

    Attributes:
        code: SDK category for the failure.
        native_error: The backend's original error number, when supplied by the platform.
    """
    def __init__(self, code: ErrorCode, message: str, native_error: int | None = None):
        """Creates an SDK failure with a message and optional native error number.

        Args:
            code: SDK category for the failure.
            message: Human-readable description.
            native_error: The backend's original error number, when supplied by the platform.
        """
        super().__init__(message)
        self.code = code
        self.native_error = native_error


class CancellationReason(IntEnum):
    """Identifies what canceled an operation.

    Attributes:
        REQUESTED: The caller requested cancellation.
        OWNER_CLOSED: The owning window closed.
        APPLICATION_STOPPING: The application began shutting down.
    """
    REQUESTED = 1
    OWNER_CLOSED = 2
    APPLICATION_STOPPING = 3


class OperationCanceled(CancelledError):
    """Reports why an SDK operation was canceled.

    Attributes:
        reason: Cause of cancellation.
    """
    def __init__(self, reason: CancellationReason):
        """Creates an exception that identifies what canceled the operation.

        Args:
            reason: Cause of cancellation.
        """
        super().__init__(reason.name)
        self.reason = reason


class Operation(Generic[T]):
    """Observe completion on the engine thread, or on the stream's I/O callback thread."""
    def __init__(self):
        self._future = Future()
        self._future.set_running_or_notify_cancel()
        self._id = 0
        self._lock = RLock()
        self._cancel = None
        self._release_native = None

    def __await__(self):
        """Await from an asyncio loop. Canceling the wait also requests native cancellation."""
        import asyncio
        async def wait():
            try:
                return await asyncio.wrap_future(self._future)
            except asyncio.CancelledError:
                self.request_cancel()
                raise
        return wait().__await__()

    def result(self, timeout: float | None = None) -> T:
        """Wait for the value or raise its failure. Never block the thread delivering it.

        Args:
            timeout: Maximum wait in seconds, or None to wait indefinitely.

        Returns:
            The operation's result.
        """
        return self._future.result(timeout)

    @property
    def id(self) -> int:
        """Accepted operation identifier. Stream-close notifications have no identifier."""
        return self._id

    def done(self) -> bool:
        """Whether the operation has a terminal result."""
        return self._future.done()

    def request_cancel(self) -> None:
        """Request cancellation from any thread. Completion may win the race."""
        with self._lock:
            if self._cancel and not self.done():
                self._cancel()

    def add_done_callback(self, callback: Callable[["Operation[T]"], None]) -> None:
        """Call once on completion, or on this thread if already complete.

        Args:
            callback: Callback that receives the completed operation.
        """
        def notify(_):
            try:
                callback(self)
            except BaseException:
                logging.getLogger(__name__).exception("Domleaf operation callback failed")
        self._future.add_done_callback(notify)


_pending = {}


@abi.Complete
def _complete(context, operation, result):
    op, decode, _ = _pending[context]
    try:
        value = result.contents
        if value.outcome == 2:
            raise OperationCanceled(CancellationReason(value.reason))
        if value.outcome != 1:
            raise Error(ErrorCode(value.error), abi.text_of(value.message),
                        value.native_error if value.has_native_error else None)
        answer = decode(value.value)
    except BaseException as error:
        op._future.set_exception(error)
    else:
        op._future.set_result(answer)


@abi.Release
def _release(context):
    op, _, _stream = _pending.pop(context)
    with op._lock:
        op._cancel = None
        release, op._release_native = op._release_native, None
    if release:
        release()


def submit(lib, start, cancel=None, decode=lambda _: None, *, stream=None):
    op = Operation()
    key = id(op)
    # Keep the stream alive until release so finalization cannot cancel accepted I/O.
    _pending[key] = (op, decode, stream)
    callbacks = abi.Completion(key, _complete, _release)
    out = abi.P() if stream is not None else abi.ID()
    try:
        lib.check(start(callbacks, c.byref(out)))
    except BaseException:
        _pending.pop(key)
        raise
    op._id = lib.stream_operation_id(out) if stream is not None else out.value
    with op._lock:
        if key in _pending:
            if cancel:
                op._cancel = partial(cancel, out.value)
            if stream is not None:
                op._release_native = partial(lib.stream_operation_release, out)
        elif stream is not None:
            lib.stream_operation_release(out)
    return op