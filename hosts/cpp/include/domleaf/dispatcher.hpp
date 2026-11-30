#pragma once

#include <domleaf/operation.hpp>

namespace domleaf {
class Application;

/// Schedules work on the application thread.
class Dispatcher final {
public:
    /// Copy construction is disabled.
    Dispatcher(const Dispatcher&) = delete;

    /// Copy assignment is disabled.
    Dispatcher& operator=(const Dispatcher&) = delete;

    /// Posts a fire-and-forget action.
    /// Call from any thread while the application lives. Shutdown may discard accepted actions.
    /// @param action Callable to execute.
    /// @return True if the application accepted the action.
    DOMLEAF_HOST_API bool post(std::function<void()> action);

    /// Queues a callback and delivers its result on the UI thread.
    /// Cancellation before execution skips the action.
    /// @tparam Action Callable type.
    /// @tparam T Successful result type.
    /// @param action Callable to execute.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    template<class Action, class T = std::invoke_result_t<Action&>>
    Operation invoke(Action action, Completion<std::type_identity_t<T>> complete) {
        if (!complete) throw Error(ErrorCode::invalid_argument, "Missing dispatcher completion.");
        return schedule([action = std::move(action), complete = std::move(complete)](Result<void> delivery) mutable {
            if (auto* reason = std::get_if<CancellationReason>(&delivery)) complete(*reason);
            else if (auto* error = std::get_if<Error>(&delivery)) complete(*error);
            else complete(detail::invocation_result(action));
        });
    }

private:
    friend class Application;
    explicit Dispatcher(Application& app) : app_(app) {}
    DOMLEAF_HOST_API Operation schedule(Completion<void> complete);
    Application& app_;
};
}
