#pragma once

#include <domleaf/property_model.hpp>

class DispatchModel final : public domleaf::PropertyModel,
                            public std::enable_shared_from_this<DispatchModel> {
public:
    explicit DispatchModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Draft", draft_);
        bind_read_only("Delivered", [this] { return delivered_; });
        bind_command("Enqueue", [this, &app](const domleaf::Value&) {
            app.dispatcher().post([self = shared_from_this(), message = draft_, &app] {
                self->delivered_ = message;
                app.changed(*self, "Delivered");
            });
        });
    }

private:
    std::string draft_ = "build-042";
    std::string delivered_ = "—";
};
