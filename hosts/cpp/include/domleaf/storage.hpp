#pragma once

#include <domleaf/operation.hpp>
#include <atomic>
#include <span>
#include <vector>
#include <optional>

namespace domleaf {
enum class StorageWriteMode : std::uint32_t { create_new = 1, replace, append };
class StorageFile;
class WindowDialogs;
class Application;

// An independent, non-seekable native stream. Asynchronous completions run on its
// I/O executor even after the application exits. Each write copies its input.
// Exceptions thrown by the application completion are reported to stderr on that executor.
class Stream final {
public:
    Stream(Stream&& other) noexcept : handle_(other.handle_.exchange({})) {}
    Stream& operator=(Stream&& other) noexcept {
        if (this != &other) handle_.store(other.handle_.exchange({}));
        return *this;
    }
    DOMLEAF_HOST_API std::size_t read(std::span<std::uint8_t> destination) const;
    DOMLEAF_HOST_API void write(std::span<const std::uint8_t> data) const;
    DOMLEAF_HOST_API void flush() const;
    // Cancels pending I/O and requests close without waiting for the worker.
    DOMLEAF_HOST_API void close() const;
    DOMLEAF_HOST_API Operation read_async(std::size_t count, Completion<std::vector<std::uint8_t>> complete) const;
    DOMLEAF_HOST_API Operation write_async(std::span<const std::uint8_t> data, Completion<void> complete) const;
    DOMLEAF_HOST_API Operation flush_async(Completion<void> complete) const;
private:
    friend class StorageFile;
    explicit Stream(const void* handle);
    mutable std::atomic<std::shared_ptr<const void>> handle_;
};

// Copying an item shares its access grant. The immutable metadata remains readable
// after application shutdown. A provider can omit the local path.
class StorageItem {
public:
    StorageItem(const StorageItem&) = default;
    StorageItem& operator=(const StorageItem&) = default;
    DOMLEAF_HOST_API std::string name() const;
    DOMLEAF_HOST_API std::string uri() const;
    DOMLEAF_HOST_API std::optional<std::string> local_path() const;
protected:
    struct Data;
    explicit StorageItem(std::shared_ptr<Data> data) : data_(std::move(data)) {}
    std::shared_ptr<Data> data_;
    friend class WindowDialogs;
    friend class DesktopIntegration;
};
class StorageFolder final : public StorageItem {
    friend class WindowDialogs;
    using StorageItem::StorageItem;
};
class StorageFile final : public StorageItem {
    friend class WindowDialogs;
    using StorageItem::StorageItem;
public:
    // Submit on the application thread. A successful completion transfers an independent stream.
    DOMLEAF_HOST_API Operation open_read(Completion<Stream> complete) const;
    // Canceling a create or truncate can win after the OS changed the file. Changes persist.
    DOMLEAF_HOST_API Operation open_write(StorageWriteMode mode, Completion<Stream> complete) const;
private:
    Operation open(std::optional<StorageWriteMode> write, Completion<Stream> complete) const;
};
}
