#pragma once

#include <domleaf/property_model.hpp>

class DispatchModel final : public domleaf::PropertyModel,
                            public std::enable_shared_from_this<DispatchModel> {
public:
    explicit DispatchModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Draft", draft_);
        bind_read_only("Delivered", [this] { return delivered_; });
        const auto enqueue = bind_command("Enqueue", [this, &app](const domleaf::Value&) {
            app.post([self = shared_from_this(), message = draft_, &app] {
                self->delivered_ = message;
                app.changed(*self, "Delivered");
            });
        });
        bind_command("EnqueueOnKey", [enqueue](const domleaf::Value& parameter, domleaf::DomEvent& event) {
            constexpr std::uint32_t lock_modifiers = 16 | 32;
            if (event.is_composing || (event.modifiers & ~lock_modifiers) != 0
                || (event.key != "Enter" && event.key != " ")) {
                return;
            }

            event.prevent_default();
            if (!event.repeat) {
                enqueue->execute(parameter);
            }
        });
    }

private:
    std::string draft_ = "build-042";
    std::string delivered_ = "—";
};