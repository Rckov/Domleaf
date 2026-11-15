#include "history.hpp"

#include "model.hpp"

#include <algorithm>

namespace taskmgr {

History::History(domleaf::Application& app, ModelPtr strings) : Page(app), rows_(list()) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    expose("Usage", rows_);
    expose("SortColumn", sort_column_);
    expose("Descending", descending_);
    bind_search(search_, [this] { refresh(); });
    bind_command("Clear", [this](const Value&) {
        usage_.clear();
        refresh();
    });
    bind_command("Sort", [this](const Value& value) {
        const auto& column = std::get<std::string>(value);
        assign(descending_, column == sort_column_ ? !descending_ : column != "Name", "Descending");
        assign(sort_column_, column, "SortColumn");
        refresh();
    });
}

void History::update(std::span<const Process> current, std::span<const Process> previous) {
    std::map<ProcessId, const Process*> by_id;
    for (const auto& process : previous) {
        by_id.emplace(process.id, &process);
    }
    for (auto& entry : usage_) {
        entry.second.running = false;
    }
    for (const auto& process : current) {
        auto& usage = usage_.try_emplace(folded(process.name), Usage{process.name}).first->second;
        usage.running = true;
        if (auto old = by_id.find(process.id); old != by_id.end()) {
            const auto& before = *old->second;
            if (process.cpu_ticks && process.read && process.written && before.cpu_ticks && before.read && before.written) {
                usage.cpu += *process.cpu_ticks - *before.cpu_ticks;
                usage.read += *process.read - *before.read;
                usage.written += *process.written - *before.written;
            }
        }
    }
    refresh();
}

void History::refresh() {
    const auto search = folded(search_);
    std::vector<const Usage*> matches;
    for (const auto& [name, entry] : usage_) {
        if (name.find(search) != std::wstring::npos) {
            matches.push_back(&entry);
        }
    }
    std::ranges::sort(matches, [&](const Usage* left, const Usage* right) {
        auto order = std::strong_ordering::equal;
        if (sort_column_ == "Cpu") {
            order = left->cpu <=> right->cpu;
        } else if (sort_column_ == "Read") {
            order = left->read <=> right->read;
        } else if (sort_column_ == "Written") {
            order = left->written <=> right->written;
        }
        if (order == 0) {
            order = folded(left->name) <=> folded(right->name);
        }
        return descending_ ? order > 0 : order < 0;
    });
    std::vector<Value> rows;
    for (const auto* entry : matches) {
        rows.emplace_back(record({{"Name", entry->name}, {"Running", entry->running}, {"Cpu", entry->cpu / 10000000},
                                  {"Read", entry->read}, {"Written", entry->written}}));
    }
    assign(rows_, list(std::move(rows)), "Usage");
}

}