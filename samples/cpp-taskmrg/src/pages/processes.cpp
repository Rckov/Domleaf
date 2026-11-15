#include "processes.hpp"
#include "model.hpp"
#include "services/administration.hpp"

#include <algorithm>
#include <ranges>

namespace taskmgr {

class ProcessRow final : public Record {
public:
    explicit ProcessRow(const Process& process)
        : Record({
              {"Id", record({{"Pid", std::int64_t(process.id.pid)}, {"Created", nullable(process.id.created)}})},
              {"Name", process.name},
              {"Path", nullable(process.path)},
              {"Owner", process.owner ? Value(record({{"User", process.owner->user}})) : Value{}},
              {"Threads", nullable(process.threads)},
              {"Cpu", nullable(process.cpu)},
              {"WorkingSet", nullable(process.memory)},
              {"IoRate", nullable(process.io_rate)},
              {"Hung", process.hung},
          }), id(process.id) {}

    const ProcessId id;
};

namespace {

std::strong_ordering process_order(const Process& left, const Process& right, std::string_view column) {
    if (column == "Pid") {
        return left.id.pid <=> right.id.pid;
    }
    if (column == "Status") {
        return left.hung <=> right.hung;
    }
    if (column == "Threads") {
        return left.threads <=> right.threads;
    }
    if (column == "Memory") {
        return left.memory <=> right.memory;
    }
    if (column == "User") {
        return folded(left.owner ? left.owner->user : "") <=> folded(right.owner ? right.owner->user : "");
    }
    const auto compare_number = [](const auto& a, const auto& b) {
        return a < b ? std::strong_ordering::less : b < a ? std::strong_ordering::greater : std::strong_ordering::equal;
    };
    if (column == "Cpu") {
        return compare_number(left.cpu, right.cpu);
    }
    if (column == "Disk") {
        return compare_number(left.io_rate, right.io_rate);
    }
    return std::strong_ordering::equal;
}

}

Processes::Processes(domleaf::Application& app, ModelPtr strings, ModelPtr run_task,
                     PostOperation post_operation)
    : Page(app), post_operation_(std::move(post_operation)),
      user_processes_(list()), system_processes_(list()) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    bind_read_only("RunTask", [run_task = std::move(run_task)] { return run_task; });
    expose("Latest", latest_);
    expose("UserProcesses", user_processes_);
    expose("SystemProcesses", system_processes_);
    expose("Selected", selected_);
    expose("SortColumn", sort_column_);
    expose("Descending", descending_);
    expose("UserExpanded", user_expanded_);
    expose("SystemExpanded", system_expanded_);
    expose("Error", error_);
    bind_search(search_, [this] { refresh(); });
    bind_command("Sort", [this](const Value& value) {
        const auto& column = std::get<std::string>(value);
        assign(descending_, column == sort_column_ ? !descending_ : column != "Name" && column != "User",
               "Descending");
        assign(sort_column_, column, "SortColumn");
        refresh();
    });
    bind_command("Select", [this](const Value& value) { select(value); });
    end_ = bind_command("End", [this](const Value&) { end_selected(); },
                   [this](const Value&) { return selected_ && !ending_; });
    bind_command("DismissError", [this](const Value&) { assign(error_, {}, "Error"); });
    bind_command("ToggleUser", [this](const Value&) { assign(user_expanded_, !user_expanded_, "UserExpanded"); });
    bind_command("ToggleSystem", [this](const Value&) { assign(system_expanded_, !system_expanded_, "SystemExpanded"); });
}

void Processes::update(std::shared_ptr<const Snapshot> snapshot, ModelPtr latest) {
    snapshot_ = std::move(snapshot);
    assign(latest_, std::move(latest), "Latest");
    refresh();
}

void Processes::select(const Value& value) {
    auto row = std::dynamic_pointer_cast<ProcessRow>(std::get<ModelPtr>(value));
    if (!row) {
        throw std::invalid_argument("Expected a process row.");
    }
    assign(selected_, std::move(row), "Selected");
    app_.changed(*end_);
}

void Processes::end_selected() {
    if (ending_) {
        return;
    }
    const auto id = selected_->id;
    ending_ = true;
    app_.changed(*end_);
    post_operation_([id] { end_process(id); }, [this](std::string error) {
        ending_ = false;
        app_.changed(*end_);
        assign(error_, std::move(error), "Error");
    });
}

void Processes::refresh() {
    if (!snapshot_) {
        return;
    }
    const auto search = folded(search_);
    std::vector<const Process*> matches;
    for (const auto& process : snapshot_->processes) {
        if (folded(process.name).find(search) != std::wstring::npos) {
            matches.push_back(&process);
        }
    }
    std::ranges::sort(matches, [&](const Process* left, const Process* right) {
        auto order = process_order(*left, *right, sort_column_);
        if (order == 0) {
            order = folded(left->name) <=> folded(right->name);
        }
        return descending_ ? order > 0 : order < 0;
    });
    std::vector<Value> users, system;
    std::shared_ptr<ProcessRow> selected;
    for (const auto* process : matches) {
        auto item = std::make_shared<ProcessRow>(*process);
        if (selected_ && selected_->id == process->id) {
            selected = item;
        }
        (process->owner && process->owner->session != 0 ? users : system).emplace_back(std::move(item));
    }
    assign(user_processes_, list(std::move(users)), "UserProcesses");
    assign(system_processes_, list(std::move(system)), "SystemProcesses");
    assign(selected_, std::move(selected), "Selected");
    app_.changed(*end_);
}

}