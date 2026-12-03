"""DOM access during a command or window update."""
import ctypes as c
from threading import get_ident
from typing import NamedTuple
from . import _abi as a
from .operations import Error, ErrorCode


class Point(NamedTuple):
    """A position in CSS pixels.

    Attributes:
        x: Horizontal coordinate in CSS pixels.
        y: Vertical coordinate in CSS pixels.
    """
    x: float
    y: float


class Rect(NamedTuple):
    """A rectangle in CSS pixels.

    Attributes:
        x: Horizontal coordinate in CSS pixels.
        y: Vertical coordinate in CSS pixels.
        width: Horizontal extent in CSS pixels.
        height: Vertical extent in CSS pixels.
    """
    x: float
    y: float
    width: float
    height: float


class Document(a.BorrowedOrRetained):
    """DOM access on the UI thread during an event or update_dom callback. The document and its nodes expire when that callback returns. Queries return snapshots; new nodes do not compile bindings. Imperative changes do not write the model and may be overwritten by a binding refresh."""
    @classmethod
    def _borrow(cls, lib, handle):
        self = object.__new__(cls)
        self._lib, self._handle, self._thread = lib, handle, get_ident()
        return self

    def _verify_access(self):
        if not self._handle:
            raise Error(ErrorCode.DISPOSED, "The DOM callback has ended.")
        if self._thread != get_ident():
            raise Error(ErrorCode.WRONG_THREAD, "DOM access requires the UI thread.")

    def _call(self, name, *args):
        self._verify_access()
        self._lib.check(getattr(self._lib, "dom_" + name)(self._handle, *args))

    def _nodes(self, name, *args):
        values = a.Nodes()
        self._call(name, *args, c.byref(values))
        try:
            return [Node._borrow(self, values.data[i]) for i in range(values.length)]
        finally:
            self._lib.nodes_free(values)

    def _one(self, name, *args):
        value = a.ID()
        self._call(name, *args, c.byref(value))
        return Node._borrow(self, value.value) if value.value else None

    def _query(self, root, selector, first):
        nodes = self._nodes("query", root, a.view(selector), first)
        return next(iter(nodes), None) if first else nodes

    def query_selector(self, selector: str) -> "Node | None":
        """Finds the first match for a CSS selector.

        Args:
            selector: CSS selector to match.

        Returns:
            The first matching node, or None if there is no match.
        """
        return self._query(0, selector, True)

    def query_selector_all(self, selector: str) -> list["Node"]:
        """Collects matches for a CSS selector in document order.

        Args:
            selector: CSS selector to match.

        Returns:
            A snapshot of the matching handles, empty when there are no matches.
        """
        return self._query(0, selector, False)

    def create_element(self, tag: str) -> "Node":
        """Creates a detached element. Insert it before the callback returns to keep it.

        Args:
            tag: HTML tag name.

        Returns:
            The detached element in this document.
        """
        return self._one("create_element", a.view(tag))

    def create_text(self, text: str) -> "Node":
        """Creates a detached text node. Insert it before the callback returns to keep it.

        Args:
            text: Literal text for the new node.

        Returns:
            The detached text node in this document.
        """
        return self._one("create_text", a.view(text))

    def clear_focus(self):
        """Clears keyboard focus in the document."""
        self._call("focus", 0)

    def _point(self, node):
        p = a.Point()
        self._call("scroll_position", node, c.byref(p))
        return Point(p.x, p.y)

    @property
    def scroll_position(self) -> Point:
        """Current scroll offset in CSS pixels."""
        return self._point(0)

    def scroll_to(self, x: float, y: float):
        """Sets the horizontal and vertical scroll offsets in CSS pixels.

        Args:
            x: Horizontal scroll offset in CSS pixels.
            y: Vertical scroll offset in CSS pixels.
        """
        self._call("scroll_to", 0, x, y)


class Node(a.BorrowedOrRetained):
    """An element or text node borrowed from a Document callback. Deleted nodes cannot be used. Attribute operations require an element; invalid selectors and tree operations throw Error."""
    @classmethod
    def _borrow(cls, document, identifier):
        self = object.__new__(cls)
        self._doc, self._id = document, identifier
        return self

    def __eq__(self, other):
        """Compares node identity within one document callback, even after the callback ends.

        Args:
            other: Node to compare with this handle.

        Returns:
            True if the handles identify the same node in the same document.
        """
        if not isinstance(other, Node):
            return NotImplemented
        return self._doc is other._doc and self._id == other._id

    def __hash__(self):
        """Computes a hash from document and node identity.

        Returns:
            A hash suitable for collections that compare nodes by identity.
        """
        return hash((self._doc, self._id))

    def query_selector(self, selector: str) -> "Node | None":
        """Finds the first match for a CSS selector.

        Args:
            selector: CSS selector to match.

        Returns:
            The first matching node, or None if there is no match.
        """
        return self._doc._query(self._id, selector, True)

    def query_selector_all(self, selector: str) -> list["Node"]:
        """Collects matches for a CSS selector in document order.

        Args:
            selector: CSS selector to match.

        Returns:
            A snapshot of the matching handles, empty when there are no matches.
        """
        return self._doc._query(self._id, selector, False)

    @property
    def parent(self) -> "Node | None":
        """Parent node, or None if the node has no parent."""
        return self._doc._one("parent", self._id)

    @property
    def children(self) -> list["Node"]:
        """Snapshot of the node's children in document order."""
        return self._doc._nodes("children", self._id)

    def _text(self, name, *args):
        value = a.Bytes()
        found = a.B(1)
        extra = [c.byref(found)] if name == "get_attribute" else []
        self._doc._call(name, self._id, *args, c.byref(value), *extra)
        try:
            return a.text_of(value) if found.value else None
        finally:
            self._doc._lib.bytes_free(value)

    @property
    def tag(self) -> str:
        """The element tag, or an empty string for a text node."""
        return self._text("tag")

    @property
    def text(self) -> str:
        """Text content of this node."""
        return self._text("get_text")

    @text.setter
    def text(self, value: str):
        self._doc._call("set_text", self._id, a.view(value))

    def get_attribute(self, name: str) -> str | None:
        """Reads an attribute by name.

        Args:
            name: Attribute name.

        Returns:
            The attribute text, or None if the attribute is absent.
        """
        return self._text("get_attribute", a.view(name))

    def set_attribute(self, name: str, value: str):
        """Sets or replaces an attribute.

        Args:
            name: Attribute name.
            value: Value to assign.
        """
        self._doc._call("set_attribute", self._id, a.view(name), a.view(value))

    def remove_attribute(self, name: str):
        """Removes the named attribute if present.

        Args:
            name: Attribute name.
        """
        self._doc._call("remove_attribute", self._id, a.view(name))

    def insert(self, child: "Node", before: "Node | None" = None):
        """Moves a node before another child, or appends it when before is None. All nodes must belong to this callback's document.

        Args:
            child: Node to insert into this node.
            before: Existing child to insert before, or None to append.
        """
        if child._doc is not self._doc or (before and before._doc is not self._doc):
            raise ValueError("All nodes must belong to the same document callback.")
        self._doc._call("insert", self._id, child._id, before._id if before else 0)

    def remove(self):
        """Removes this node and its subtree from the document."""
        self._doc._call("remove", self._id)

    def focus(self):
        """Moves keyboard focus to this node if it can receive focus."""
        self._doc._call("focus", self._id)

    @property
    def bounds(self) -> Rect:
        """Geometry in CSS pixels from the most recent layout."""
        r = a.Rect()
        self._doc._call("rect", self._id, c.byref(r))
        return Rect(r.x, r.y, r.width, r.height)

    @property
    def scroll_position(self) -> Point:
        """Current scroll offset in CSS pixels."""
        return self._doc._point(self._id)

    def scroll_to(self, x: float, y: float):
        """Sets the horizontal and vertical scroll offsets in CSS pixels.

        Args:
            x: Horizontal scroll offset in CSS pixels.
            y: Vertical scroll offset in CSS pixels.
        """
        self._doc._call("scroll_to", self._id, x, y)

    def scroll_into_view(self):
        """Scrolls the containing view to show this node."""
        self._doc._call("scroll_into_view", self._id)