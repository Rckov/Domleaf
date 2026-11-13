#pragma once

#include "services/resources.hpp"
#include "pages/page.hpp"

namespace taskmgr {

class Settings final : public Page {
public:
    using Changed = std::function<void(bool)>;

    Settings(domleaf::Application& app, Resources& resources, std::shared_ptr<Strings> strings,
             Preferences preferences, Changed changed);
    const Preferences& preferences() const noexcept { return preferences_; }

private:
    void change(Preferences next);

    Resources& resources_;
    std::shared_ptr<Strings> strings_;
    Preferences preferences_;
    Changed changed_;
    domleaf::ModelPtr preferences_model_;
};

}