#pragma once

#include <domleaf/operation.hpp>

namespace domleaf {
class Application;

class Dispatcher final {
public:
    Dispatcher(const Dispatcher&) = delete;
    Dispatcher& operator=(const Dispatcher&) = delete;

    // Any thread while the application lives. Accepted fire-and-forget actions can be
    // discarded at shutdown. Returns false if the engine stopped accepting work.
    DOMLEAF_HOST_API bool post(std::function<void()> action);

    // Starts work on the UI thread. Completion receives the result on that thread;
    // cancellation before execution skips the action.
    template<class Action, class T = std::invoke_result_t<Action&>>
    Operation invoke(Action action, Completion<std::type_identity_t<T>> complete) {
        if (!complete) throw Error(ErrorCode::invalid_argument, "Missing dispatcher completion.");
        return schedule([action = std::move(action), complete = std::move(complete)](Result<void> delivery) mutable {
            if (auto* reason = std::get_if<CancellationReason>(&delivery)) complete(*reason);
            else if (auto* error = std::get_if<Error>(&delivery)) complete(*error);
            else {
                auto run = [&]() -> Result<T> {
                    try {
                        if constexpr (std::is_void_v<T>) {
                            std::invoke(action);
                            return std::monostate{};
                        } else {
                            return std::invoke(action);
                        }
                    } catch (const Error& error) { return error; }
                    catch (const std::exception& error) { return Error(ErrorCode::internal_failure, error.what()); }
                    catch (...) { return Error(ErrorCode::internal_failure, "Dispatcher action failed."); }
                };
                complete(run());
            }
        });
    }

private:
    friend class Application;
    explicit Dispatcher(Application& app) : app_(app) {}
    DOMLEAF_HOST_API Operation schedule(Completion<void> complete);
    Application& app_;
};
}
