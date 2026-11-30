#pragma once

#include <domleaf/observable_model.hpp>

class FocusModel final : public domleaf::ObservableModel {
public:
    explicit FocusModel(domleaf::Application& app) : ObservableModel(app) {
        define_command("HandleKey", [](const domleaf::Value&, domleaf::DomEvent& event) {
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
