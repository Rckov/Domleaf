#pragma once

#include <domleaf/property_model.hpp>

namespace taskmgr {

class RunTask final : public domleaf::PropertyModel {
public:
    using Start = std::function<void(std::string, bool)>;

    RunTask(domleaf::Application& app, Start start);
    void complete(std::string error);

private:
    void set_running(bool running);
    void set_open(bool open);

    domleaf::Application& app_;
    bool open_ = false;
    bool elevated_ = false;
    bool running_ = false;
    std::string target_;
    std::string error_;
    std::shared_ptr<domleaf::Command> open_command_;
    std::shared_ptr<domleaf::Command> cancel_command_;
    std::shared_ptr<domleaf::Command> run_command_;
};

}