#pragma once

#include <domleaf/property_model.hpp>

class FocusModel final : public domleaf::PropertyModel {
public:
    explicit FocusModel(domleaf::Application& app) : PropertyModel(app) {
        bind_command("HandleKey", [](const domleaf::Value&, domleaf::DomEvent& event) {
            if (event.key != "Escape") {
                return;
            }

            event.prevent_default();
            if (auto filter = event.document().query_selector("#filter")) {
                filter->focus();
            }
        });
    }
};
