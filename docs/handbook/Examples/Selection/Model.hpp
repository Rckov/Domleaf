#pragma once

#include <domleaf/property_model.hpp>

class Sections final : public domleaf::Model {
public:
    std::optional<std::size_t> size() const override { return names_.size(); }
    domleaf::Value at(std::size_t index) const override { return names_.at(index); }

private:
    std::vector<std::string> names_{"Разметка", "Модель", "Окно"};
};

class SelectionModel final : public domleaf::PropertyModel {
public:
    explicit SelectionModel(domleaf::Application& app) : PropertyModel(app) {
        bind_read_only("Items", [items = std::make_shared<Sections>()] { return items; });
        bind("Choice", choice_);
    }

private:
    std::string choice_ = "Разметка";
};
