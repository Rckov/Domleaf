#pragma once

#include <domleaf/observable_model.hpp>

class ConditionModel final : public domleaf::ObservableModel {
public:
    explicit ConditionModel(domleaf::Application& app) : ObservableModel(app) {
        define_property<bool>("Expanded", false);
    }

};