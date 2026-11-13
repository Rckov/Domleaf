#pragma once

#include "pages/page.hpp"

#include <array>

namespace taskmgr {

struct Snapshot;

class Performance final : public Page {
public:
    Performance(domleaf::Application& app, domleaf::ModelPtr strings);
    void update(domleaf::ModelPtr latest, const Snapshot& snapshot, double memory_load,
                std::optional<double> traffic);

private:
    void refresh();

    domleaf::ModelPtr latest_;
    domleaf::ModelPtr cpu_plot_;
    domleaf::ModelPtr memory_plot_;
    domleaf::ModelPtr disk_plot_;
    domleaf::ModelPtr network_plot_;
    std::string resource_ = "Cpu";
    double traffic_scale_ = 0;
    std::array<std::optional<double>, 60> cpu_{};
    std::array<std::optional<double>, 60> memory_{};
    std::array<std::optional<double>, 60> disk_{};
    std::array<std::optional<double>, 60> network_{};
};

}