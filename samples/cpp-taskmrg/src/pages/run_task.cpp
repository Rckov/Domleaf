#include "run_task.hpp"

namespace taskmgr {
namespace {

constexpr std::string_view whitespace = " \r\n\t";

}

RunTask::RunTask(domleaf::Application& app, Start start)
    : PropertyModel(app), app_(app) {
    using domleaf::Command;
    using domleaf::Value;

    open_command_ = std::make_shared<Command>([this](const Value&) { set_open(true); });
    cancel_command_ = std::make_shared<Command>([this](const Value&) { set_open(false); });
    run_command_ = std::make_shared<Command>([this, start = std::move(start)](const Value&) {
        const auto first = target_.find_first_not_of(whitespace);
        const auto last = target_.find_last_not_of(whitespace);
        set_running(true);
        start(target_.substr(first, last - first + 1), elevated_);
    }, [this](const Value&) {
        return !running_ && target_.find_first_not_of(whitespace) != std::string::npos;
    });

    bind_read_only("IsOpen", [this] { return open_; });
    bind_read_only("Error", [this]() -> const std::string& { return error_; });
    bind_read_only("Open", [this] { return open_command_; });
    bind_read_only("Cancel", [this] { return cancel_command_; });
    bind_read_only("Run", [this] { return run_command_; });
    bind("Target", [this]() -> const std::string& { return target_; }, [this](std::string target) {
        if (target_ != target) {
            target_ = std::move(target);
            app_.changed(*run_command_);
        }
    });
    bind("Elevated", elevated_);
}

void RunTask::set_running(bool running) {
    running_ = running;
    app_.changed(*run_command_);
}

void RunTask::complete(std::string error) {
    set_running(false);
    if (error_ != error) {
        error_ = std::move(error);
        app_.changed(*this, "Error");
    }
    if (error_.empty()) {
        set_open(false);
    }
}

void RunTask::set_open(bool open) {
    if (open_ != open) {
        open_ = open;
        app_.changed(*this, "IsOpen");
    }
}

}