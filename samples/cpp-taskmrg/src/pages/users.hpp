#pragma once

#include "page.hpp"
#include "services/system.hpp"

namespace taskmgr {

class SessionRow;

class Users final : public Page {
public:
    Users(domleaf::Application& app, domleaf::ModelPtr strings, PostOperation post_operation);
    void update(const std::vector<Session>& sessions);

private:
    void select(const domleaf::Value& value);
    void run_operation(void (*operation)(DWORD), bool& busy, const domleaf::Command& command);

    PostOperation post_operation_;
    domleaf::ModelPtr sessions_;
    std::shared_ptr<SessionRow> selected_;
    std::shared_ptr<domleaf::Command> disconnect_;
    std::shared_ptr<domleaf::Command> sign_out_;
    std::shared_ptr<domleaf::Command> confirm_sign_out_;
    std::string error_;
    bool confirming_ = false;
    bool disconnecting_ = false;
    bool signing_out_ = false;
};

}