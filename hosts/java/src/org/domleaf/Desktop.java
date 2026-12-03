package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.*;

/** Desktop actions submitted on the application thread. A successful launch means the system accepted the target. Cancellation cannot undo an accepted external launch. */
public final class Desktop {
    /** A service or preference that the application can query for availability. */
    public enum Capability {
        /** Choose a single file. */
        OPEN_FILE,
        /** Choose multiple files. */
        OPEN_FILES,
        /** Choose a single folder. */
        OPEN_FOLDER,
        /** Choose multiple folders. */
        OPEN_FOLDERS,
        /** Choose a file destination. */
        SAVE_FILE,
        /** Show a window-owned message. */
        MESSAGE_DIALOG,
        /** Open a selected file for reading. */
        READ_STORAGE,
        /** Open a selected file for writing. */
        WRITE_STORAGE,
        /** Launch a URI in its registered handler. */
        OPEN_URI,
        /** Open a selected item with its registered handler. */
        OPEN_ITEM,
        /** Show an item in its file manager. */
        REVEAL_ITEM,
        /** Read or replace plain text on the clipboard. */
        CLIPBOARD_TEXT,
        /** Read the platform color scheme. */
        THEME,
        /** Read the platform preference for reduced motion. */
        REDUCED_MOTION
    }

    /** Color scheme reported by the platform. */
    public enum Theme {
        /** The platform supplied no known theme. */
        UNSPECIFIED,
        /** The platform prefers a light color scheme. */
        LIGHT,
        /** The platform prefers a dark color scheme. */
        DARK
    }

    /** Action accepted by the file manager. */
    public enum RevealResult {
        /** The file manager accepted a request to select the item. */
        SELECTION_REQUESTED,
        /** The file manager opened the containing folder. */
        CONTAINER_OPENED
    }

    /**
     * Platform preferences observed together.
     *
     * @param theme Color scheme reported by the platform.
     * @param reducedMotion True if reduced motion is requested, false if disabled, or null if unknown.
     */
    public record Preferences(Theme theme, Boolean reducedMotion) {}

    /**
     * Availability at query time. The platform can change before a subsequent operation.
     *
     * @param available Services reported available by the platform.
     * @param canDisableOverwriteConfirmation Whether the save picker can omit its overwrite prompt.
     */
    public record Capabilities(Set<Capability> available, boolean canDisableOverwriteConfirmation) {
        /**
         * Copies the available services into a snapshot.
         *
         * @param available Services reported available by the platform.
         * @param canDisableOverwriteConfirmation Whether the save picker can omit its overwrite prompt.
         */
        public Capabilities {
            available = Set.copyOf(available);
        }
    }

    private final Application app;

    Desktop(Application app) {
        this.app = app;
    }

    static Preferences preferences(MemorySegment data) {
        int motion = data.get(U, 4);
        return new Preferences(
                Theme.values()[data.get(U, 0)], motion == 0 ? null : Boolean.valueOf(motion == 2));
    }

    static Capabilities capabilities(MemorySegment p) {
        var data = p.reinterpret(CAPABILITIES.byteSize());
        var set = EnumSet.noneOf(Capability.class);
        for (var cap : Capability.values())
            if ((data.get(J, 0) & (1L << cap.ordinal())) != 0) set.add(cap);
        return new Capabilities(set, data.get(B, 8) != 0);
    }

    /**
     * Asks the platform to open a URI with its registered handler. The URI must use HTTP, HTTPS or mailto.
     *
     * @param uri Absolute URI to pass to the platform.
     * @return Completes when the platform accepts the launch request.
     */
    public Operation<Void> openUri(String uri) {
        try (var a = Arena.ofConfined()) {
            return app.submit(false, "desktop_open_uri", p -> null, view(a, uri));
        }
    }

    /**
     * Asks the platform to open the selected storage item.
     *
     * @param item Storage item to open or reveal.
     * @return Completes when the platform accepts the request to open the item.
     */
    public Operation<Void> openItem(StorageItem item) {
        return item.use(p -> app.submit(false, "desktop_open_item", v -> null, p));
    }

    /**
     * Asks the file manager to show the selected storage item.
     *
     * @param item Storage item to open or reveal.
     * @return Completes with the action accepted by the file manager.
     */
    public Operation<RevealResult> reveal(StorageItem item) {
        return item.use(
                p ->
                        app.submit(
                                false,
                                "desktop_reveal",
                                v -> RevealResult.values()[v.reinterpret(4).get(U, 0) - 1],
                                p));
    }
}