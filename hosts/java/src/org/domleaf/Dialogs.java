package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;
import java.util.*;
import java.util.function.Function;

/** Submit on the UI thread of the open owner. Requests share a FIFO queue per owner. Cancellation, owner closure and application shutdown cancel accepted requests. */
public final class Dialogs {
    /** Button combinations supported by a message dialog. */
    public enum Buttons {
        /** The OK button. */
        OK,
        /** Offers OK and Cancel. */
        OK_CANCEL,
        /** Offers Yes and No. */
        YES_NO,
        /** Offers Yes, No and Cancel. */
        YES_NO_CANCEL
    }

    /** Choice returned by a message dialog. */
    public enum Choice {
        /** The OK button. */
        OK,
        /** The user chose Cancel or dismissed a dialog that permits cancellation. */
        CANCEL,
        /** The user chose Yes. */
        YES,
        /** The user chose No. */
        NO
    }

    /**
     * Extensions are written without dots. Selection filters describe the picker UI.
     *
     * @param name Label displayed for this file type.
     * @param extensions Filename extensions offered by this filter.
     * @param mimeTypes Media types used to select matching files.
     */
    public record FileFilter(String name, List<String> extensions, List<String> mimeTypes) {
        /**
         * Copies the extensions and media types offered by the picker.
         *
         * @param name Label displayed for this file type.
         * @param extensions Filename extensions offered by this filter.
         * @param mimeTypes Media types used to select matching files.
         */
        public FileFilter {
            extensions = List.copyOf(extensions);
            mimeTypes = List.copyOf(mimeTypes);
        }
    }

    /** File and folder picker settings. The runtime copies values at submission. */
    public static final class Options {
        /** Creates options with a single selection and overwrite confirmation enabled. */
        public Options() {}

        /** Caption displayed by the picker. */
        public String title = "";

        /** Suggested save filename without a directory. */
        public String filename = "";

        /** Default save extension without a leading dot. */
        public String extension = "";

        /** Permit more than one selection in an open picker. */
        public boolean multiple;

        /** Ask before overwriting an existing destination. */
        public boolean confirmOverwrite = true;

        /** Initial folder from a live picker grant, or null to use the platform default. */
        public StorageItem startFolder;

        /** File types offered in the open or save picker. */
        public List<FileFilter> filters = List.of();
    }

    private final Window win;

    Dialogs(Window win) {
        this.win = win;
    }

    /**
     * Queues a message on this owner's UI thread. Closing its owner or canceling the request cancels the operation. Clicking Cancel returns the Cancel choice.
     *
     * @param title Caption displayed by the platform.
     * @param buttons Buttons offered by the message dialog.
     * @return Completes with the choice made in the dialog.
     * @param message Text displayed by the message dialog.
     * @param defaultButton Button selected by default, or null for the platform default.
     */
    public Operation<Choice> showMessage(
            String title, String message, Buttons buttons, Choice defaultButton) {
        try (var a = Arena.ofConfined()) {
            var o = a.allocate(MESSAGEOPTIONS);
            copy(o, 0, view(a, title));
            copy(o, 16, view(a, message));
            o.set(U, 32, buttons.ordinal() + 1);
            o.set(U, 36, defaultButton == null ? 0 : defaultButton.ordinal() + 1);
            return win.app.submit(
                    false,
                    "show_message",
                    p -> Choice.values()[p.reinterpret(4).get(U, 0) - 1],
                    win.id(),
                    o);
        }
    }

    /**
     * Opens the owner's file picker.
     *
     * @param options Settings for this request.
     * @return Completes with the selected files, or an empty list on user dismissal. Close each returned item.
     */
    public Operation<List<StorageItem>> openFiles(Options options) {
        return pick(1, options, List::copyOf);
    }

    /**
     * Opens the owner's folder picker.
     *
     * @param options Settings for this request.
     * @return Completes with the selected folders, or an empty list on user dismissal. Close each returned item.
     */
    public Operation<List<StorageItem>> openFolders(Options options) {
        return pick(2, options, List::copyOf);
    }

    /**
     * Chooses a save destination. Selecting a file leaves its contents unchanged.
     *
     * @param options Settings for this request.
     * @return Completes with the selected destination, or null on user dismissal. Close the returned item.
     */
    public Operation<StorageItem> saveFile(Options options) {
        return pick(3, options, items -> items.isEmpty() ? null : items.getFirst());
    }

    private MemorySegment strings(Arena a, List<String> values) {
        if (values.isEmpty()) return NIL;
        var array = a.allocate(STRINGVIEW, values.size());
        for (int i = 0; i < values.size(); i++) copy(array, 16L * i, view(a, values.get(i)));
        return array;
    }

    private <T> Operation<T> pick(
            int kind, Options options, Function<List<StorageItem>, T> result) {
        try (var a = Arena.ofConfined()) {
            var o = a.allocate(PICKEROPTIONS);
            o.set(U, 0, kind);
            o.set(B, 4, (byte) (options.multiple ? 1 : 0));
            o.set(B, 5, (byte) (options.confirmOverwrite ? 1 : 0));
            copy(o, 8, view(a, options.title));
            copy(o, 24, view(a, options.filename));
            copy(o, 40, view(a, options.extension));
            var filters = List.copyOf(options.filters);
            if (!filters.isEmpty()) {
                var array = a.allocate(FILEFILTER, filters.size());
                for (int i = 0; i < filters.size(); i++) {
                    var f = filters.get(i);
                    var dest = array.asSlice(i * 48L, 48);
                    copy(dest, 0, view(a, f.name));
                    dest.set(P, 16, strings(a, f.extensions));
                    dest.set(J, 24, f.extensions.size());
                    dest.set(P, 32, strings(a, f.mimeTypes));
                    dest.set(J, 40, f.mimeTypes.size());
                }
                o.set(P, 64, array);
                o.set(J, 72, filters.size());
            }
            Function<MemorySegment, Operation<T>> start =
                    folder -> {
                        o.set(P, 56, folder);
                        return win.app.submit(
                                false,
                                "pick",
                                p -> {
                                    var selected = p.reinterpret(STORAGEITEMS.byteSize());
                                    long count = selected.get(J, 8);
                                    var data = selected.get(P, 0).reinterpret(count * 8);
                                    var items = new ArrayList<StorageItem>();
                                    try {
                                        for (long i = 0; i < count; i++)
                                            items.add(
                                                    new StorageItem(
                                                            win.app, data.getAtIndex(P, i)));
                                        return result.apply(items);
                                    } catch (Throwable error) {
                                        items.forEach(StorageItem::close);
                                        throw error;
                                    }
                                },
                                win.id(),
                                o);
                    };
            return options.startFolder == null ? start.apply(NIL) : options.startFolder.use(start);
        }
    }
}