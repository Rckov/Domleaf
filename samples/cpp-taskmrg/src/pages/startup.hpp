#pragma once

#include "page.hpp"
#include "services/system.hpp"

namespace taskmgr {

class Startup final : public Page {
public:
    Startup(domleaf::Application& app, domleaf::ModelPtr strings);
    void refresh();

private:
    std::vector<StartupEntry> entries_;
    domleaf::ModelPtr rows_;
    std::string search_;
};

}