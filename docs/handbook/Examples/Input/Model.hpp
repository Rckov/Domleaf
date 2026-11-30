#pragma once

#include <domleaf/observable_model.hpp>

class InputModel final : public domleaf::ObservableModel {
public:
    explicit InputModel(domleaf::Application& app) : ObservableModel(app) {
        define_property<std::string>("Title", "Domleaf.Studio");
    }

};
