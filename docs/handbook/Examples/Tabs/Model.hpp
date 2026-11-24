#pragma once

#include <domleaf/property_model.hpp>

class TabsModel final : public domleaf::PropertyModel {
public:
    explicit TabsModel(domleaf::Application& app) : PropertyModel(app) {
        bind("Section", section_);
    }

private:
    std::string section_ = "view";
};
