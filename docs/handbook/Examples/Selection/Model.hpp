#pragma once

#include <domleaf/list_model.hpp>

class SelectionModel final : public domleaf::ObservableModel {
public:
    explicit SelectionModel(domleaf::Application& app) : ObservableModel(app) {
        auto items = std::make_shared<domleaf::ListModel<std::string>>(
            app, std::vector<std::string>{"Разметка", "Модель", "Окно"});
        define_computed("Items", [items] { return items; });
        define_property<std::string>("Choice", "Разметка");
    }
};
