#pragma once

#include <domleaf/property_model.hpp>

class ConditionModel final : public domleaf::PropertyModel {
public:
    explicit ConditionModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Expanded", expanded_);
        bind_command("ToggleOnSpace", [this](const domleaf::Value&, domleaf::DomEvent& event) {
            constexpr std::uint32_t lock_modifiers = 16 | 32;
            if (event.is_composing || (event.modifiers & ~lock_modifiers) != 0 || event.key != " ") {
                return;
            }

            event.prevent_default();
            if (!event.repeat) {
                set("Expanded", !expanded_);
            }
        });
    }

private:
    bool expanded_ = false;
};