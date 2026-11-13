#pragma once

#include "page.hpp"
#include "services/system.hpp"

#include <span>

namespace taskmgr {

class History final : public Page {
public:
    History(domleaf::Application& app, domleaf::ModelPtr strings);

    void update(std::span<const Process> current, std::span<const Process> previous);

private:
    void refresh();

    struct Usage {
        std::string name;
        bool running = true;
        std::int64_t cpu = 0;
        std::int64_t read = 0;
        std::int64_t written = 0;
    };

    std::map<std::wstring, Usage> usage_;
    domleaf::ModelPtr rows_;
    std::string search_;
    std::string sort_column_ = "Cpu";
    bool descending_ = true;
};

}