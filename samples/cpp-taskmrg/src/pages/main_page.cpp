#include "main_page.hpp"

namespace taskmgr {

MainPage::MainPage(domleaf::Application& app, domleaf::ModelPtr strings, domleaf::ModelPtr settings,
                   domleaf::ModelPtr run_task) : Page(app) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    bind_read_only("Settings", [settings = std::move(settings)] { return settings; });
    bind_read_only("RunTask", [run_task = std::move(run_task)] { return run_task; });
    expose("Page", page_);
    expose("ProcessCount", process_count_);
    bind_command("Navigate", [this](const domleaf::Value& page) { assign(page_, std::get<std::string>(page), "Page"); });
}

void MainPage::set_process_count(std::int64_t count) {
    assign(process_count_, count, "ProcessCount");
}

}