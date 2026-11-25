#pragma once

#include <domleaf/property_model.hpp>

class CommandModel final : public domleaf::PropertyModel {
public:
    explicit CommandModel(domleaf::Application& app) : PropertyModel(app) {
        bind_read_only("Count", [this] { return count_; });
        const auto increment = bind_command("Increment", [this, &app](const domleaf::Value&) {
            ++count_;
            app.changed(*this, "Count");
        });
        bind_command("IncrementOnKey", [increment](const domleaf::Value& parameter, domleaf::DomEvent& event) {
            constexpr std::uint32_t lock_modifiers = 16 | 32;
            if (event.is_composing || (event.modifiers & ~lock_modifiers) != 0
                || (event.key != "Enter" && event.key != " ")) {
                return;
            }

            event.prevent_default();
            if (!event.repeat) {
                increment->execute(parameter);
            }
        });
    }

private:
    std::int64_t count_ = 0;
};