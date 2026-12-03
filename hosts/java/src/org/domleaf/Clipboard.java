package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.Arena;

/** Plain text on the system clipboard associated with an open window. A pending operation is canceled when the window closes or the event loop ends. Cancellation ends the wait with a typed reason. */
public final class Clipboard {
    private final Window win;

    Clipboard(Window win) {
        this.win = win;
    }

    /**
     * Reads plain text from the clipboard.
     *
     * @return Completes with the text, an empty string for empty text, or null if no text format is available.
     */
    public Operation<String> getText() {
        return win.app.submit(
                false,
                "clipboard_get_text",
                p -> p.equals(NIL) ? null : text(p.reinterpret(16)),
                win.id());
    }

    /**
     * Replaces the clipboard contents with plain text.
     *
     * @param text Plain text to place on the clipboard, including an empty string.
     * @return Completes when the clipboard accepts the text.
     */
    public Operation<Void> setText(String text) {
        try (var a = Arena.ofConfined()) {
            return win.app.submit(false, "clipboard_set_text", p -> null, win.id(), view(a, text));
        }
    }
}