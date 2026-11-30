#pragma once

#include <domleaf/observable_model.hpp>

class TabsModel final : public domleaf::ObservableModel {
public:
    explicit TabsModel(domleaf::Application& app) : ObservableModel(app) {
        define_property<std::string>("Section", "view");
    }

};
