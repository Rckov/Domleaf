package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.*;

/** A retained picker grant. Metadata is copied at selection time. Close when finished. */
public final class StorageItem extends NativeResource implements AutoCloseable {
    /** How to open a sequential file stream. */
    public enum Mode {
        /** Open an existing file for reading. */
        READ,
        /** Creates a file and fails if it already exists. */
        CREATE_NEW,
        /** Creates a file or truncates the existing file. */
        REPLACE,
        /** Opens a file for writing at the end, creating it if needed. */
        APPEND
    }

    private final Application app;
    private final String name, uri, localPath;
    private final boolean folder;

    StorageItem(Application app, MemorySegment handle) {
        super(app.lib, handle, "storage_item");
        this.app = app;
        try (var a = Arena.ofConfined()) {
            var info = a.allocate(STORAGEITEMINFO);
            lib.checked("storage_item_info", handle, info);
            name = text(info.asSlice(0, 16));
            uri = text(info.asSlice(16, 16));
            String path = text(info.asSlice(32, 16));
            localPath = path.isEmpty() ? null : path;
            folder = info.get(U, 48) == 2;
        } catch (Throwable error) {
            drop();
            throw error;
        }
    }

    /** {@return display name supplied by the storage provider} */
    public String name() {
        return name;
    }

    /** {@return provider address of the selected item} */
    public String uri() {
        return uri;
    }

    /** {@return the local filesystem path, or {@code null} when the provider supplies none} */
    public String localPath() {
        return localPath;
    }

    /** {@return whether this grant identifies a folder} */
    public boolean isFolder() {
        return folder;
    }

    /**
     * Open a sequential file on the UI thread. The stream can outlive this item and the application.
     *
     * @param mode How to open the file.
     * @return Completes with a caller-owned sequential stream.
     */
    public Operation<StorageStream> open(Mode mode) {
        return use(
                h ->
                        app.submit(
                                false,
                                "storage_open",
                                p -> new StorageStream(lib, p),
                                h,
                                mode.ordinal()));
    }

    /** Release this storage item. Streams already opened from it remain usable. */
    @Override
    public void close() {
        drop();
    }
}