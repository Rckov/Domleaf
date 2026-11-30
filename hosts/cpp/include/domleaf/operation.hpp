#pragma once

#include <domleaf/diagnostics.hpp>
#include <functional>
#include <memory>
#include <type_traits>
#include <utility>
#include <variant>

namespace domleaf {
namespace detail { struct OperationOwner; }

enum class CancellationReason : std::uint32_t {
    requested = 1, owner_closed = 2, application_stopping = 3,
};

template<class T>
using Result = std::variant<std::conditional_t<std::is_void_v<T>, std::monostate, T>, CancellationReason, Error>;
template<class T>
using Completion = std::function<void(Result<T>)>;

namespace detail {
template<class F>
auto invocation_result(F&& work) -> Result<std::invoke_result_t<F&>> {
    try {
        if constexpr (std::is_void_v<std::invoke_result_t<F&>>) {
            std::invoke(work);
            return std::monostate{};
        } else {
            return std::invoke(work);
        }
    } catch (const Error& error) { return error; }
    catch (const std::exception& error) { return Error(ErrorCode::internal_failure, error.what()); }
    catch (...) { return Error(ErrorCode::internal_failure, "Application callback failed."); }
}
}

// Dropping this handle leaves the accepted callback registered. A moved-from handle has ID zero.
class Operation final {
public:
    Operation(const Operation&) = delete;
    Operation& operator=(const Operation&) = delete;
    Operation(Operation&& other) noexcept
        : owner_(std::move(other.owner_)), io_(std::move(other.io_)), id_(std::exchange(other.id_, 0)) {}
    Operation& operator=(Operation&& other) noexcept {
        owner_ = std::move(other.owner_);
        io_ = std::move(other.io_);
        id_ = std::exchange(other.id_, 0);
        return *this;
    }
    std::uint64_t id() const noexcept { return id_; }
    // Cancel from any thread. Engine operations complete on the UI thread and stream
    // operations on their I/O executor. Late cancellation leaves a terminal result unchanged.
    DOMLEAF_HOST_API void cancel() const;

private:
    friend class Application;
    friend class Stream;
    Operation(std::shared_ptr<const void> io, std::uint64_t id) : io_(std::move(io)), id_(id) {}
    Operation(std::weak_ptr<detail::OperationOwner> owner, std::uint64_t id)
        : owner_(std::move(owner)), id_(id) {}
    std::weak_ptr<detail::OperationOwner> owner_;
    std::shared_ptr<const void> io_;
    std::uint64_t id_;
};
}
