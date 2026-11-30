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

// Dropping this handle leaves the accepted callback registered. A moved-from handle has ID zero.
class Operation final {
public:
    Operation(const Operation&) = delete;
    Operation& operator=(const Operation&) = delete;
    Operation(Operation&& other) noexcept
        : owner_(std::move(other.owner_)), id_(std::exchange(other.id_, 0)) {}
    Operation& operator=(Operation&& other) noexcept {
        owner_ = std::move(other.owner_);
        id_ = std::exchange(other.id_, 0);
        return *this;
    }
    std::uint64_t id() const noexcept { return id_; }
    // Idempotent from any thread while this handle lives. Completion still arrives on the UI thread.
    DOMLEAF_HOST_API void cancel() const;

private:
    friend class Application;
    Operation(std::weak_ptr<detail::OperationOwner> owner, std::uint64_t id)
        : owner_(std::move(owner)), id_(id) {}
    std::weak_ptr<detail::OperationOwner> owner_;
    std::uint64_t id_;
};
}
