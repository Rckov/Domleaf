#pragma once

#include <domleaf/observable_model.hpp>

class CommandModel final : public domleaf::ObservableModel {
public:
    explicit CommandModel(domleaf::Application& app) : ObservableModel(app) {
        auto count = define_property<std::int64_t>("Count", 0);
        define_command("Increment", [count](const domleaf::Value&) { count.set(count.get() + 1); });
    }

};