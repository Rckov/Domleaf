#pragma once

#include <domleaf/operation.hpp>

namespace domleaf {
class Application;

/// Runs work on the application's UI thread.
class Dispatcher final {
public:
    /// Copy construction is disabled.
    Dispatcher(const Dispatcher&) = delete;

    /// Copy assignment is disabled.
    Dispatcher& operator=(const Dispatcher&) = delete;

    /// Queues work from any thread. Accepted work still in the queue can be discarded at shutdown.
    /// @param action Work to run on the UI thread.
    /// @return True if the application accepted the callback.
    DOMLEAF_HOST_API bool post(std::function<void()> action);

    /// Queues the callback on the UI thread. Cancellation does not interrupt user code that has started.
    /// @tparam Action Callable type.
    /// @tparam T Successful result type.
    /// @param action Function to invoke on the UI thread.
    /// @param complete Receives the callback's result, cancellation reason or error on the UI thread.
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
