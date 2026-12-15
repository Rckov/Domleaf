package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.*;

/** DOM access on the UI thread during an event or updateDom callback. The document and its nodes expire when that callback returns. Queries return snapshots; new nodes do not compile bindings. Imperative changes do not write the model and may be overwritten by a binding refresh. */
public final class Document {
    /**
     * A position in CSS pixels.
     *
     * @param x Horizontal coordinate in CSS pixels.
     * @param y Vertical coordinate in CSS pixels.
     */
    public record Point(double x, double y) {}

    /**
     * A rectangle in CSS pixels.
     *
     * @param x Horizontal coordinate in CSS pixels.
     * @param y Vertical coordinate in CSS pixels.
     * @param width Horizontal extent in CSS pixels.
     * @param height Vertical extent in CSS pixels.
     */
    public record Rect(double x, double y, double width, double height) {}

    final Abi lib;
    private final Thread thread = Thread.currentThread();
    private MemorySegment handle;

    Document(Abi lib, MemorySegment handle) {
        this.lib = lib;
        this.handle = handle;
    }

    void end() {
        handle = NIL;
    }

    void verifyAccess() {
        if (Thread.currentThread() != thread)
            throw new DomleafException(
                    ErrorCode.WRONG_THREAD, "DOM access requires the UI thread.");
        if (handle.equals(NIL))
            throw new DomleafException(ErrorCode.DISPOSED, "Document callback ended.");
    }

    void call(String name, Object... args) {
        verifyAccess();
        var actual = new Object[args.length + 1];
        actual[0] = handle;
        System.arraycopy(args, 0, actual, 1, args.length);
        lib.checked("dom_" + name, actual);
    }

    List<Node> nodes(String name, Object... args) {
        try (var arena = Arena.ofConfined()) {
            var output = arena.allocate(NODES);
            var params = Arrays.copyOf(args, args.length + 1);
            params[args.length] = output;
            call(name, params);
            try {
                int length = Math.toIntExact(output.get(J, 8));
                var ids = output.get(P, 0).reinterpret((long) length * 8);
                var list = new ArrayList<Node>(length);
                for (int i = 0; i < length; i++) list.add(new Node(this, ids.getAtIndex(J, i)));
                return List.copyOf(list);
            } finally {
                lib.call("nodes_free", output);
            }
        }
    }

    List<Node> query(long root, String selector, boolean first) {
        try (var arena = Arena.ofConfined()) {
            return nodes("query", root, view(arena, selector), (byte) (first ? 1 : 0));
        }
    }

    /**
     * Finds the first match for a CSS selector.
     *
     * @param selector CSS selector to match.
     * @return The first matching node, or null if there is no match.
     */
    public Node querySelector(String selector) {
        return query(0, selector, true).stream().findFirst().orElse(null);
    }

    /**
     * Collects matches for a CSS selector in document order.
     *
     * @param selector CSS selector to match.
     * @return A snapshot of the matching handles, empty when there are no matches.
     */
    public List<Node> querySelectorAll(String selector) {
        return query(0, selector, false);
    }

    private Node create(String kind, String value) {
        try (var arena = Arena.ofConfined()) {
            var out = arena.allocate(J);
            call(kind, view(arena, value), out);
            return new Node(this, out.get(J, 0));
        }
    }

    /**
     * Creates a detached element. Insert it before the callback returns to keep it.
     *
     * @param tag HTML tag name.
     * @return The detached element in this document.
     */
    public Node createElement(String tag) {
        return create("create_element", tag);
    }

    /**
     * Creates a detached text node. Insert it before the callback returns to keep it.
     *
     * @param text Literal text for the new node.
     * @return The detached text node in this document.
     */
    public Node createText(String text) {
        return create("create_text", text);
    }

    /** Clears keyboard focus in the document. */
    public void clearFocus() {
        call("focus", 0L);
    }

    Point scroll(long node) {
        try (var arena = Arena.ofConfined()) {
            var out = arena.allocate(POINT);
            call("scroll_position", node, out);
            return new Point(out.get(D, 0), out.get(D, 8));
        }
    }

    /** {@return current scroll offset in CSS pixels} */
    public Point scrollPosition() {
        return scroll(0);
    }

    /**
     * Sets the horizontal and vertical scroll offsets in CSS pixels.
     *
     * @param x Horizontal scroll offset in CSS pixels.
     * @param y Vertical scroll offset in CSS pixels.
     */
    public void scrollTo(double x, double y) {
        call("scroll_to", 0L, x, y);
    }
}