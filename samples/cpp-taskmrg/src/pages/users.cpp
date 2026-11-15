#include "users.hpp"

#include "model.hpp"

#include <algorithm>
#include <array>

namespace taskmgr {

namespace {

constexpr std::array session_states{
    "Active", "Connected", "ConnectQuery", "Shadow", "Disconnected", "Idle", "Listen", "Reset", "Down", "Init",
};

}

class SessionRow final : public Record {
public:
    explicit SessionRow(const Session& session)
        : Record({{"Id", std::int64_t(session.id)}, {"User", session.user}, {"Station", session.station},
                  {"State", std::string(session_states.at(session.state))}}),
          id(session.id) {}

    const DWORD id;
};

Users::Users(domleaf::Application& app, ModelPtr strings, PostOperation post_operation)
    : Page(app), post_operation_(std::move(post_operation)), sessions_(list()) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    expose("Sessions", sessions_);
    expose("Selected", selected_);
    expose("Confirming", confirming_);
    expose("Error", error_);
    bind_command("Select", [this](const Value& value) { select(value); });
    disconnect_ = bind_command("Disconnect", [this](const Value&) {
        run_operation(disconnect_session, disconnecting_, *disconnect_);
    }, [this](const Value&) { return selected_ && !disconnecting_; });
    sign_out_ = bind_command("SignOut", [this](const Value&) { assign(confirming_, true, "Confirming"); },
                        [this](const Value&) { return selected_ != nullptr; });
    confirm_sign_out_ = bind_command("ConfirmSignOut", [this](const Value&) {
        run_operation(logoff_session, signing_out_, *confirm_sign_out_);
    }, [this](const Value&) { return selected_ && !signing_out_; });
    bind_command("Cancel", [this](const Value&) { assign(confirming_, false, "Confirming"); });
    bind_command("DismissError", [this](const Value&) { assign(error_, {}, "Error"); });
}

void Users::select(const Value& value) {
    auto row = std::dynamic_pointer_cast<SessionRow>(std::get<ModelPtr>(value));
    if (!row) {
        throw std::invalid_argument("Expected a session row.");
    }
    if (!selected_ || selected_->id != row->id) {
        assign(confirming_, false, "Confirming");
        assign(selected_, std::move(row), "Selected");
    }
}

void Users::run_operation(void (*operation)(DWORD), bool& busy, const domleaf::Command& command) {
    const DWORD id = selected_->id;
    assign(confirming_, false, "Confirming");
    if (busy) {
        return;
    }
    busy = true;
    app_.changed(command);
    post_operation_([id, operation] { operation(id); }, [this, &busy, &command](std::string error) {
        busy = false;
        app_.changed(command);
        assign(error_, std::move(error), "Error");
    });
}

void Users::update(const std::vector<Session>& sessions) {
    std::shared_ptr<SessionRow> selected;
    std::vector<Value> rows;
    rows.reserve(sessions.size());
    for (const auto& session : sessions) {
        auto item = std::make_shared<SessionRow>(session);
        if (selected_ && selected_->id == session.id) {
            selected = item;
        }
        rows.emplace_back(std::move(item));
    }
    if (selected_ && !selected) {
        assign(confirming_, false, "Confirming");
    }
    assign(sessions_, list(std::move(rows)), "Sessions");
    assign(selected_, std::move(selected), "Selected");
    for (const auto& command : {disconnect_, sign_out_, confirm_sign_out_}) {
        app_.changed(*command);
    }
}

}