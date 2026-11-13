#pragma once

#include "page.hpp"
#include "services/system.hpp"

namespace taskmgr {

class ServiceRow;

class Services final : public Page {
public:
    Services(domleaf::Application& app, domleaf::ModelPtr strings, PostOperation post_operation);
    void update(std::shared_ptr<const Snapshot> snapshot, domleaf::ModelPtr latest);
    void refresh();

private:
    void select(const domleaf::Value& value);
    void run_operation(ServiceAction action, bool& busy, const domleaf::Command& command);

    PostOperation post_operation_;
    std::shared_ptr<const Snapshot> snapshot_;
    domleaf::ModelPtr latest_;
    domleaf::ModelPtr services_;
    std::shared_ptr<ServiceRow> selected_;
    std::shared_ptr<domleaf::Command> start_;
    std::shared_ptr<domleaf::Command> stop_;
    std::shared_ptr<domleaf::Command> restart_;
    std::string search_;
    std::string error_;
    std::string sort_column_ = "Name";
    bool descending_ = false;
    bool starting_ = false;
    bool stopping_ = false;
    bool restarting_ = false;
};

}