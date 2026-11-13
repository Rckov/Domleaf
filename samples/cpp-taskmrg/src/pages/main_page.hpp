#pragma once

#include "pages/page.hpp"

namespace taskmgr {

class MainPage final : public Page {
public:
    MainPage(domleaf::Application& app, domleaf::ModelPtr strings, domleaf::ModelPtr settings,
             domleaf::ModelPtr run_task);
    void set_process_count(std::int64_t count);

private:
    std::string page_ = "Processes";
    std::optional<std::int64_t> process_count_;
};

}