#pragma once

#include <domleaf/property_model.hpp>

class ConditionModel final : public domleaf::PropertyModel {
public:
    explicit ConditionModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Expanded", expanded_);
    }

private:
    bool expanded_ = false;
};
