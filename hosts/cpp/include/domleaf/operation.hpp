#pragma once

#include <domleaf/diagnostics.hpp>
#include <functional>
#include <memory>
#include <type_traits>
#include <utility>
#include <variant>

namespace domleaf {
namespace detail { struct OperationOwner; }

/// Cause of cancellation of an accepted operation.
enum class CancellationReason : std::uint32_t {
    /// The caller requested cancellation.
    requested = 1,

    /// The owning window closed.
    owner_closed = 2,

    /// The application began shutting down.
    application_stopping = 3,
};

/// Terminal outcome of an operation. Success without a value is represented by std::monostate.
/// @tparam T Successful result type.
template<class T>
using Result = std::variant<std::conditional_t<std::is_void_v<T>, std::monostate, T>, CancellationReason, Error>;

/// Receives the terminal result of an accepted operation.
/// @tparam T Successful result type.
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

/// A movable handle for requesting cancellation.
/// Dropping this handle leaves the accepted callback registered. A moved-from handle has ID zero.
class Operation final {
public:
    /// Copy construction is disabled.
    Operation(const Operation&) = delete;

    /// Copy assignment is disabled.
    Operation& operator=(const Operation&) = delete;

    /// Transfers the operation handle from another instance.
    /// @param other Handle to move from.
    Operation(Operation&& other) noexcept
        : owner_(std::move(other.owner_)), io_(std::move(other.io_)), id_(std::exchange(other.id_, 0)) {}

    /// Replaces this handle with the source handle.
    /// @param other Handle to move from.
    /// @return This handle after the transfer.
    Operation& operator=(Operation&& other) noexcept {
        owner_ = std::move(other.owner_);
        io_ = std::move(other.io_);
        id_ = std::exchange(other.id_, 0);
        return *this;
    }

    /// Reads the operation identifier.
    /// @return The accepted operation ID, or zero after a move.
    std::uint64_t id() const noexcept { return id_; }

    /// Requests cancellation while the operation is pending.
    /// Cancel from any thread. Engine operations complete on the UI thread and stream operations on their I/O executor. Late cancellation leaves a terminal result unchanged.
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
