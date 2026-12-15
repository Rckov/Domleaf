package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.List;

/** An element or text node borrowed from a Document callback. Deleted nodes cannot be used. Attribute operations require an element; invalid selectors and tree operations throw DomleafException. */
public final class Node {
    private final Document doc;
    private final long id;

    Node(Document doc, long id) {
        this.doc = doc;
        this.id = id;
    }

    /**
     * Compares document and node identity.
     *
     * @param value Object to compare with this node.
     * @return True if the handles identify the same node in the same document.
     */
    @Override
    public boolean equals(Object value) {
        return value instanceof Node n && doc == n.doc && id == n.id;
    }

    /**
     * Computes a hash from document and node identity.
     *
     * @return A hash suitable for collections that compare nodes by identity.
     */
    @Override
    public int hashCode() {
        return 31 * doc.hashCode() + Long.hashCode(id);
    }

    private String read(String operation, String attr) {
        try (var arena = Arena.ofConfined()) {
            var out = arena.allocate(BYTES);
            var found = arena.allocate(B);
            if (attr != null) doc.call(operation, id, view(arena, attr), out, found);
            else doc.call(operation, id, out);
            try {
                return attr != null && found.get(B, 0) == 0 ? null : Abi.text(out);
            } finally {
                doc.lib.call("bytes_free", out);
            }
        }
    }

    /** {@return the element tag, or an empty string for a text node} */
    public String tag() {
        return read("tag", null);
    }

    /** {@return text content of this node} */
    public String text() {
        return read("get_text", null);
    }

    /**
     * Replace the contents of this node with text.
     *
     * @param value Value supplied by the caller.
     */
    public void setText(String value) {
        try (var a = Arena.ofConfined()) {
            doc.call("set_text", id, view(a, value));
        }
    }

    /**
     * Reads an attribute by name.
     *
     * @param name Attribute name.
     * @return The attribute text, or null if the attribute is absent.
     */
    public String getAttribute(String name) {
        return read("get_attribute", java.util.Objects.requireNonNull(name));
    }

    /**
     * Sets or replaces an attribute.
     *
     * @param name Attribute name.
     * @param value Value to assign.
     */
    public void setAttribute(String name, String value) {
        try (var a = Arena.ofConfined()) {
            doc.call("set_attribute", id, view(a, name), view(a, value));
        }
    }

    /**
     * Removes the named attribute if present.
     *
     * @param name Attribute name.
     */
    public void removeAttribute(String name) {
        try (var a = Arena.ofConfined()) {
            doc.call("remove_attribute", id, view(a, name));
        }
    }

    /** {@return parent node, or null if the node has no parent} */
    public Node parent() {
        try (var a = Arena.ofConfined()) {
            var out = a.allocate(J);
            doc.call("parent", id, out);
            return out.get(J, 0) == 0 ? null : new Node(doc, out.get(J, 0));
        }
    }

    /** {@return snapshot of the node's children in document order} */
    public List<Node> children() {
        return doc.nodes("children", id);
    }

    /**
     * Finds the first match for a CSS selector.
     *
     * @param selector CSS selector to match.
     * @return The first matching node, or null if there is no match.
     */
    public Node querySelector(String selector) {
        return doc.query(id, selector, true).stream().findFirst().orElse(null);
    }

    /**
     * Collects matches for a CSS selector in document order.
     *
     * @param selector CSS selector to match.
     * @return A snapshot of the matching handles, empty when there are no matches.
     */
    public List<Node> querySelectorAll(String selector) {
        return doc.query(id, selector, false);
    }

    /**
     * Moves a node before another child, or appends it when before is null. All nodes must belong to this callback's document.
     *
     * @param child Node to insert into this node.
     * @param before Existing child to insert before, or null to append.
     */
    public void insert(Node child, Node before) {
        if (child.doc != doc || (before != null && before.doc != doc))
            throw new IllegalArgumentException("Different document.");
        doc.call("insert", id, child.id, before == null ? 0L : before.id);
    }

    /** Removes this node and its subtree from the document. */
    public void remove() {
        doc.call("remove", id);
    }

    /** Moves keyboard focus to this node if it can receive focus. */
    public void focus() {
        doc.call("focus", id);
    }

    /** {@return geometry in CSS pixels from the most recent layout} */
    public Document.Rect bounds() {
        try (var a = Arena.ofConfined()) {
            var out = a.allocate(RECT);
            doc.call("rect", id, out);
            return new Document.Rect(out.get(D, 0), out.get(D, 8), out.get(D, 16), out.get(D, 24));
        }
    }

    /** {@return current scroll offset in CSS pixels} */
    public Document.Point scrollPosition() {
        return doc.scroll(id);
    }

    /**
     * Sets the horizontal and vertical scroll offsets in CSS pixels.
     *
     * @param x Horizontal scroll offset in CSS pixels.
     * @param y Vertical scroll offset in CSS pixels.
     */
    public void scrollTo(double x, double y) {
        doc.call("scroll_to", id, x, y);
    }

    /** Scrolls the containing view to show this node. */
    public void scrollIntoView() {
        doc.call("scroll_into_view", id);
    }
}