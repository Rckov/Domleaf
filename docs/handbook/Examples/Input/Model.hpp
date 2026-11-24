#pragma once

#include <domleaf/property_model.hpp>

class InputModel final : public domleaf::PropertyModel {
public:
    explicit InputModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Title", title_);
    }

private:
    std::string title_ = "Domleaf.Studio";
};
