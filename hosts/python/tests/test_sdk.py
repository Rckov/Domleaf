"""Run with python -m unittest discover -s hosts/python/tests -v.
For the ABI rejection test, set DOMLEAF_TEST_ABI7_DLL to the DLL built from native/tests/windows/abi7.c.
"""
import ctypes as c
import weakref
import os
from contextlib import nullcontext
from dataclasses import dataclass
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from typing import Optional
import unittest
from unittest.mock import patch

TESTS = Path(__file__).resolve().parent
ROOT = TESTS.parents[2]
SDK = TESTS.parent / "src"
DLL = Path(os.environ.get("DOMLEAF_TEST_DLL", ROOT / "target/release/Domleaf.dll")).resolve()
sys.path.insert(0, str(SDK))

from domleaf import Application, CancellationReason, Command, DiagnosticCode, Dialogs, Error, ErrorCode
from domleaf import FileFilter, Model, OperationCanceled
from domleaf import _abi as abi
from domleaf.binding import Host


class AbiTests(unittest.TestCase):
    def test_bundled_runtime_must_be_an_amd64_image_in_the_installed_package(self):
        with TemporaryDirectory() as root:
            module = Path(root).resolve() / "_abi.py"
            module.touch()
            dll = module.parent / "native" / "win-x64" / "Domleaf.dll"
            dll.parent.mkdir(parents=True)
            with patch.object(abi.__spec__, "origin", str(module)):
                with self.assertRaises(FileNotFoundError):
                    abi.packaged_library()
                dll.write_bytes(b"MZ")
                with self.assertRaisesRegex(OSError, "header"):
                    abi.packaged_library()
                with DLL.open("rb") as stream:
                    image = bytearray(stream.read(4096))
                offset = int.from_bytes(image[60:64], "little")
                dll.write_bytes(image)
                self.assertEqual(abi.packaged_library(), dll)
                image[offset + 4:offset + 6] = b"\x64\xaa"
                dll.write_bytes(image)
                with self.assertRaisesRegex(OSError, "AMD64"):
                    abi.packaged_library()

    def test_x64_layouts(self):
        lines = (ROOT / "native/tests/windows/layout-x64.txt").read_text(encoding="ascii").splitlines()
        self.assertEqual(len({line.split()[0] for line in lines}), 20)
        for line in lines:
            name, size, alignment, *fields = line.split()
            struct = getattr(abi, name)
            expected = {key: int(offset) for key, offset in (field.split("=") for field in fields)}
            with self.subTest(struct=struct.__name__):
                self.assertEqual((c.sizeof(struct), c.alignment(struct)), (int(size), int(alignment)))
                self.assertEqual({name: getattr(struct, name).offset for name, _ in struct._fields_}, expected)

    @unittest.skipUnless(os.environ.get("DOMLEAF_TEST_ABI7_DLL"), "requires the ABI 7 test DLL")
    def test_incompatible_library(self):
        with self.assertRaises(Error) as caught:
            Application(os.environ["DOMLEAF_TEST_ABI7_DLL"], lambda _: None)
        self.assertEqual(caught.exception.code, ErrorCode.ABI_MISMATCH)


class BindingTests(unittest.TestCase):
    def test_frozen_model_ownership(self):
        @dataclass(frozen=True)
        class Options(Model):
            enabled: bool = True

        changes = []
        host = Host(SimpleNamespace(notify=lambda obj, name: changes.append(name)))
        model = Options()
        key = host.acquire(model)
        self.assertEqual(host.acquire(model), key)
        host.release(key)
        model.notify("bound")
        host.release(key)
        model.notify("released")
        self.assertEqual(changes, ["bound"])
        ref = weakref.ref(model)
        del model
        self.assertIsNone(ref())

    def test_property_callbacks(self):
        Count = int

        class Options:
            __slots__ = ("limit",)
            # With future annotations, limit: "typing.Optional[int]" retains its quotes.
            __annotations__ = {"limit": "'typing.Optional[int]'"}

        class Input(Options):
            __slots__ = ("saved", "enabled", "number", "ratio")
            enabled: bool | None
            number: "Optional[int]"
            ratio: Optional[float]
            if sys.version_info >= (3, 14):
                related: UnresolvedModel

            @property
            def count(self):
                raise AttributeError("getter failed")

            @count.setter
            def count(self, value: Count):
                self.saved = value

        reports = []
        host = Host(SimpleNamespace(_report=reports.append))
        model = Input()
        key = host.acquire(model)
        try:
            for name, value, result in (("count", "12", 12), ("enabled", "false", False),
                                        ("number", "42", 42), ("ratio", "1.25", 1.25),
                                        ("limit", "3", 3)):
                with self.subTest(property=name):
                    incoming = abi.Value(kind=4, text=abi.view(value))
                    self.assertTrue(host.table.set_property(None, key, abi.view(name), c.byref(incoming)))
                    actual = model.saved if name == "count" else getattr(model, name)
                    self.assertIs(type(actual), type(result))
                    self.assertEqual(actual, result)
                    if name != "count":
                        self.assertTrue(host.table.set_property(None, key, abi.view(name), c.byref(abi.Value())))
                        self.assertIsNone(getattr(model, name))
            for name, code in (("count", DiagnosticCode.BINDING_READ_FAILED),
                               ("absent", DiagnosticCode.MISSING_PROPERTY)):
                self.assertFalse(host.table.get_property(None, key, abi.view(name), c.byref(abi.Value())))
                self.assertEqual((reports[-1].property_path, reports[-1].code), (name, code))
        finally:
            host.release(key)

    def test_commands_must_finish_synchronously(self):
        async def command(*args):
            pass

        host = Host(SimpleNamespace(_lib=None))
        for handler in (command, Command(command)):
            key = host.acquire(handler)
            try:
                with self.assertRaisesRegex(TypeError, "synchronously"):
                    host.execute(key, None, None, None)
            finally:
                host.release(key)


class DialogTests(unittest.TestCase):
    def test_picker_keeps_filter_snapshot_when_borrowing_folder(self):
        filters = [FileFilter("Text", ("txt",), ("text/plain",))]

        def borrow():
            # Another thread can change the list during the native retain call.
            filters.append(FileFilter("Image", ("png",)))
            return nullcontext(None)

        def submit(name, options, *, decode):
            picker = c.cast(options, abi.ptr(abi.PickerOptions)).contents
            self.assertEqual(picker.filter_count, 1)
            entry = picker.filters[0]
            self.assertEqual((entry.extension_count, entry.mime_count), (1, 1))
            self.assertEqual(abi.text_of(entry.extensions[0]), "txt")
            self.assertEqual(abi.text_of(entry.mime_types[0]), "text/plain")

        dialogs = Dialogs(SimpleNamespace(_submit=submit))
        dialogs.open_files(filters=filters, folder=SimpleNamespace(_borrow=borrow))


class OperationTests(unittest.TestCase):
    def test_shutdown_before_run(self):
        with Application(DLL, lambda _: None) as app:
            pending = app.capabilities()
            rejected = []
            def on_completion(_):
                for action in (app.run, app.close):
                    try:
                        action()
                    except Error as error:
                        rejected.append(error.code)
            pending.add_done_callback(on_completion)
            app.quit()
            with self.assertRaises(OperationCanceled) as caught:
                pending.result(2)
            self.assertEqual(caught.exception.reason, CancellationReason.APPLICATION_STOPPING)
            self.assertEqual(rejected, [ErrorCode.INVALID_STATE, ErrorCode.INVALID_STATE])
            self.assertFalse(app.dispatcher.post(lambda: None))
            # The native loop can stop before Dispatcher sees the host's stopping flag.
            self.assertFalse(app._lib.try_wake(app._handle))
            app.run()