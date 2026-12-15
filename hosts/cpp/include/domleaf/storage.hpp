#pragma once

#include <domleaf/operation.hpp>
#include <atomic>
#include <span>
#include <vector>
#include <optional>

namespace domleaf {
/// How opening a writable stream affects existing file contents.
enum class StorageWriteMode : std::uint32_t {
    /// Creates a file and fails if it already exists.
    create_new = 1,

    /// Creates a file or truncates the existing file.
    replace,

    /// Opens a file for writing at the end, creating it if needed.
    append
};
class StorageFile;
class WindowDialogs;
class Application;

/// A non-seekable stream that outlives its storage item and application. Asynchronous completions run on the I/O executor. Each write copies its input. Completion handlers should handle their own exceptions.
class Stream final {
public:
    /// Transfers ownership of the stream handle.
    /// @param other Handle to move from.
    Stream(Stream&& other) noexcept : handle_(other.handle_.exchange({})) {}

    /// Replaces this stream handle with the source handle.
    /// @param other Handle to move from.
    /// @return This stream after the transfer.
    Stream& operator=(Stream&& other) noexcept {
        if (this != &other) handle_.store(other.handle_.exchange({}));
        return *this;
    }

    /// Reads up to the size of the destination.
    /// @param destination Writable buffer for the bytes read.
    /// @return Number of bytes read. A zero-byte read into a nonempty buffer means EOF.
    DOMLEAF_HOST_API std::size_t read(std::span<std::uint8_t> destination) const;

    /// Writes the supplied bytes in order.
    /// @param data Bytes supplied by the caller.
    DOMLEAF_HOST_API void write(std::span<const std::uint8_t> data) const;

    /// Flushes pending writes.
    DOMLEAF_HOST_API void flush() const;

    /// Cancels pending I/O and requests closure without waiting.
    DOMLEAF_HOST_API void close() const;

    /// Cancels pending I/O and notifies the caller once the file has been released.
    /// Await successful write and flush completions first if their results matter.
    /// @param complete Runs once on the stream completion thread, possibly before this call returns.
    /// @throws Error For an empty callback, a closed or moved stream, or a rejected request.
    DOMLEAF_HOST_API void close_async(Completion<void> complete) const;

    /// Queues a read. Completion receives owned bytes, empty at EOF.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @param count Maximum number of bytes to read.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation read_async(std::size_t count, Completion<std::vector<std::uint8_t>> complete) const;

    /// Queues a write and copies the input before returning.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @param data Bytes supplied by the caller.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation write_async(std::span<const std::uint8_t> data, Completion<void> complete) const;

    /// Queues a flush after earlier I/O.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation flush_async(Completion<void> complete) const;
private:
    friend class StorageFile;
    explicit Stream(const void* handle);
    mutable std::atomic<std::shared_ptr<const void>> handle_;
};

/// A shared storage grant and its provider metadata.
/// Copying an item shares its access grant. The immutable metadata remains readable after application shutdown. A provider can omit the local path.
class StorageItem {
public:
    /// Shares the source item's grant and metadata.
    StorageItem(const StorageItem&) = default;

    /// Replaces this item's grant and metadata with the source item's.
    /// @return This item.
    StorageItem& operator=(const StorageItem&) = default;

    /// Display name supplied by the storage provider.
    /// @return The selected item's name.
    DOMLEAF_HOST_API std::string name() const;

    /// Provider address of the selected item.
    /// @return The item's URI.
    DOMLEAF_HOST_API std::string uri() const;

    /// Reads the filesystem location if the provider exposes one.
    /// @return A local path, or an empty optional.
    DOMLEAF_HOST_API std::optional<std::string> local_path() const;
protected:
    /// Shared state associated with a provider-issued item.
    struct Data;

    /// Constructs a handle sharing the supplied item state.
    /// @param data Shared state for this handle.
    explicit StorageItem(std::shared_ptr<Data> data) : data_(std::move(data)) {}

    /// Shared ownership of this item's state.
    std::shared_ptr<Data> data_;
    friend class WindowDialogs;
    friend class DesktopIntegration;
};

/// A selected folder that can be passed to desktop operations or used as a picker starting point.
class StorageFolder final : public StorageItem {
    friend class WindowDialogs;
    using StorageItem::StorageItem;
};

/// A selected file with permission to request a stream.
class StorageFile final : public StorageItem {
    friend class WindowDialogs;
    using StorageItem::StorageItem;
public:
    /// Submit on the application thread. The caller owns the returned sequential stream. Stream I/O may run on other threads and outlives both the application and the item.
    /// @param complete Receives a caller-owned sequential stream positioned for reading. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_read(Completion<Stream> complete) const;

    /// Opens a sequential stream independently owned by the caller. Creation and truncation may take effect before cancellation wins. Closing the item or application leaves open streams usable.
    /// @param mode How to open the file for writing.
    /// @param complete Receives a caller-owned sequential stream opened in the requested mode. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_write(StorageWriteMode mode, Completion<Stream> complete) const;
private:
    Operation open(std::optional<StorageWriteMode> write, Completion<Stream> complete) const;
};
}
