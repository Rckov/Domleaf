#pragma once

#include <domleaf/property_model.hpp>

class CommandModel final : public domleaf::PropertyModel {
public:
    explicit CommandModel(domleaf::Application& app) : PropertyModel(app) {
        bind_read_only("Count", [this] { return count_; });
        bind_command("Increment", [this, &app](const domleaf::Value&) {
            ++count_;
            app.changed(*this, "Count");
        });
    }

private:
    std::int64_t count_ = 0;
};
