#include "startup.hpp"

#include "model.hpp"

#include <algorithm>

namespace taskmgr {

Startup::Startup(domleaf::Application& app, ModelPtr strings)
    : Page(app), entries_(read_startup()) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    expose("Entries", rows_);
    bind_search(search_, [this] { refresh(); });
    bind_command("Refresh", [this](const Value&) {
        entries_ = read_startup();
        refresh();
    });
    bind_command("OpenSettings", [](const Value&) { open_target("ms-settings:startupapps"); });
    refresh();
}

void Startup::refresh() {
    const auto search = folded(search_);
    std::vector<Value> rows;
    for (const auto& entry : entries_) {
        if (folded(entry.name).find(search) != std::wstring::npos) {
            rows.emplace_back(record({{"Name", entry.name}, {"Command", entry.command}, {"Scope", entry.scope}}));
        }
    }
    assign(rows_, list(std::move(rows)), "Entries");
}

}