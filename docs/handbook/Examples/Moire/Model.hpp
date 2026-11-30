#pragma once

#include <domleaf/observable_model.hpp>

class MoireModel final : public domleaf::ObservableModel {
public:
    explicit MoireModel(domleaf::Application& app) : ObservableModel(app) {
        define_property<std::string>("Angle", "6deg");
    }

};
