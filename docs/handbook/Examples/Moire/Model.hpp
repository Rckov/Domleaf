#pragma once

#include <domleaf/property_model.hpp>

class MoireModel final : public domleaf::PropertyModel {
public:
    explicit MoireModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Angle", angle_);
    }

private:
    std::string angle_ = "6deg";
};
