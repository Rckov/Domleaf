#pragma once

#include "page.hpp"
#include "services/system.hpp"

namespace taskmgr {

class ProcessRow;

class Processes final : public Page {
public:
    Processes(domleaf::Application& app, domleaf::ModelPtr strings, domleaf::ModelPtr run_task,
              PostOperation post_operation);

    void update(std::shared_ptr<const Snapshot> snapshot, domleaf::ModelPtr latest);

private:
    void refresh();
    void select(const domleaf::Value& value);
    void end_selected();

    PostOperation post_operation_;
    std::shared_ptr<const Snapshot> snapshot_;
    domleaf::ModelPtr latest_;
    domleaf::ModelPtr user_processes_;
    domleaf::ModelPtr system_processes_;
    std::shared_ptr<ProcessRow> selected_;
    std::shared_ptr<domleaf::Command> end_;
    std::string search_;
    std::string error_;
    std::string sort_column_ = "Cpu";
    bool descending_ = true;
    bool user_expanded_ = true;
    bool system_expanded_ = true;
    bool ending_ = false;
};

}