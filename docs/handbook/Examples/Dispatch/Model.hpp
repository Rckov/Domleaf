#pragma once

#include <domleaf/observable_model.hpp>

class DispatchModel final : public domleaf::ObservableModel, public std::enable_shared_from_this<DispatchModel> {
public:
    explicit DispatchModel(domleaf::Application& app) : ObservableModel(app) {
        auto draft = define_property<std::string>("Draft", "build-042");
        auto delivered = define_property<std::string>("Delivered", "—");
        define_command("Enqueue", [this, draft, delivered, &app](const domleaf::Value&) {
            worker_ = std::jthread([owner = weak_from_this(), &app, delivered, message = draft.get()] {
                app.dispatcher().post([owner, delivered, message] {
                    if (auto model = owner.lock()) delivered.set(message);
                });
            });
        });
    }

private:
    std::jthread worker_;
};
