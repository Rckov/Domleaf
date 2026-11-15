#include "services.hpp"

#include "model.hpp"

#include <algorithm>
#include <array>

namespace taskmgr {

namespace {

constexpr std::array service_states{
    "", "Stopped", "StartPending", "StopPending", "Running", "ContinuePending", "PausePending", "Paused",
};

}

class ServiceRow final : public Record {
public:
    explicit ServiceRow(const Service& service)
        : Record({{"Name", service.name}, {"DisplayName", service.display_name},
                  {"Pid", std::int64_t(service.pid)}, {"State", std::string(service_states.at(service.state))}}),
          service(service) {}

    const Service service;
};

Services::Services(domleaf::Application& app, ModelPtr strings, PostOperation post_operation)
    : Page(app), post_operation_(std::move(post_operation)), services_(list()) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    expose("Latest", latest_);
    expose("Services", services_);
    expose("Selected", selected_);
    expose("Error", error_);
    expose("SortColumn", sort_column_);
    expose("Descending", descending_);
    bind_search(search_, [this] { refresh(); });
    bind_command("Sort", [this](const Value& value) {
        const auto& column = std::get<std::string>(value);
        assign(descending_, column == sort_column_ && !descending_, "Descending");
        assign(sort_column_, column, "SortColumn");
        refresh();
    });
    bind_command("Select", [this](const Value& value) { select(value); });
    start_ = bind_command("Start", [this](const Value&) { run_operation(ServiceAction::start, starting_, *start_); },
                     [this](const Value&) { return selected_ && selected_->service.state == SERVICE_STOPPED && !starting_; });
    stop_ = bind_command("Stop", [this](const Value&) { run_operation(ServiceAction::stop, stopping_, *stop_); },
                    [this](const Value&) { return selected_ && selected_->service.state == SERVICE_RUNNING && !stopping_; });
    restart_ = bind_command("Restart", [this](const Value&) { run_operation(ServiceAction::restart, restarting_, *restart_); },
                       [this](const Value&) { return selected_ && selected_->service.state == SERVICE_RUNNING && !restarting_; });
    bind_command("DismissError", [this](const Value&) { assign(error_, {}, "Error"); });
}

void Services::update(std::shared_ptr<const Snapshot> snapshot, ModelPtr latest) {
    snapshot_ = std::move(snapshot);
    assign(latest_, std::move(latest), "Latest");
    refresh();
}

void Services::select(const Value& value) {
    auto row = std::dynamic_pointer_cast<ServiceRow>(std::get<ModelPtr>(value));
    if (!row) {
        throw std::invalid_argument("Expected a service row.");
    }
    const auto& services = snapshot_->services;
    const auto found = std::ranges::find(services, row->service.name, &Service::name);
    if (found != services.end()) {
        assign(selected_, std::move(row), "Selected");
    }
}

void Services::run_operation(ServiceAction action, bool& busy, const domleaf::Command& command) {
    if (busy) {
        return;
    }
    busy = true;
    app_.changed(command);
    post_operation_([name = selected_->service.name, action] { change_service(name, action); },
                    [this, &busy, &command](std::string error) {
                        busy = false;
                        app_.changed(command);
                        assign(error_, std::move(error), "Error");
                    });
}

void Services::refresh() {
    if (!snapshot_) {
        return;
    }
    const auto search = folded(search_);
    std::vector<const Service*> matches;
    for (const auto& service : snapshot_->services) {
        if (folded(service.display_name).find(search) != std::wstring::npos) {
            matches.push_back(&service);
        }
    }
    std::ranges::sort(matches, [&](const Service* left, const Service* right) {
        auto order = std::strong_ordering::equal;
        if (sort_column_ == "Pid") {
            order = left->pid <=> right->pid;
        } else if (sort_column_ == "State") {
            order = left->state <=> right->state;
        }
        if (order == 0) {
            order = folded(left->display_name) <=> folded(right->display_name);
        }
        return descending_ ? order > 0 : order < 0;
    });
    std::shared_ptr<ServiceRow> selected;
    std::vector<Value> rows;
    rows.reserve(matches.size());
    for (const auto* service : matches) {
        auto item = std::make_shared<ServiceRow>(*service);
        if (selected_ && selected_->service.name == service->name) {
            selected = item;
        }
        rows.emplace_back(std::move(item));
    }
    assign(services_, list(std::move(rows)), "Services");
    assign(selected_, std::move(selected), "Selected");
    for (const auto& command : {start_, stop_, restart_}) {
        app_.changed(*command);
    }
}

}