#pragma once

#include <domleaf/list_model.hpp>

class SelectionModel final : public domleaf::ObservableModel {
public:
    explicit SelectionModel(domleaf::Application& app) : ObservableModel(app) {
        auto items = std::make_shared<domleaf::ListModel<std::string>>(
            app, std::vector<std::string>{"Markup", "Model", "Window"});
        define_computed("Items", [items] { return items; });
        define_property<std::string>("Choice", "Markup");
    }
};
