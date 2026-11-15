#include "performance.hpp"

#include "model.hpp"
#include "services/system.hpp"

#include <algorithm>

namespace taskmgr {
namespace {

template<class T>
void push(std::array<T, 60>& series, T sample) {
    std::move(series.begin() + 1, series.end(), series.begin());
    series.back() = sample;
}

ModelPtr series(const std::array<std::optional<double>, 60>& values, double scale = 1.0) {
    std::vector<Value> result;
    result.reserve(values.size());
    for (auto value : values) {
        result.push_back(value ? Value(*value / scale) : Value{});
    }
    return list(std::move(result));
}

}

Performance::Performance(domleaf::Application& app, ModelPtr strings) : Page(app) {
    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    bind_read_only("Host", [host = computer_name()] { return host; });
    expose("Latest", latest_);
    expose("Resource", resource_);
    expose("Cpu", cpu_plot_);
    expose("Memory", memory_plot_);
    expose("Disk", disk_plot_);
    expose("Network", network_plot_);
    expose("TrafficScale", traffic_scale_);
    bind_command("Show", [this](const Value& resource) { assign(resource_, std::get<std::string>(resource), "Resource"); });
    refresh();
}

void Performance::update(ModelPtr latest, const Snapshot& reading, double memory_load,
                         std::optional<double> traffic) {
    assign(latest_, std::move(latest), "Latest");
    push(cpu_, reading.cpu);
    push(memory_, std::optional(memory_load));
    push(disk_, reading.disk_active);
    push(network_, traffic);
    refresh();
}

void Performance::refresh() {
    constexpr double minimum_traffic = 128 * 1024;
    double scale = minimum_traffic;
    for (const auto& sample : network_) {
        scale = std::max(scale, sample.value_or(0));
    }
    assign(cpu_plot_, series(cpu_), "Cpu");
    assign(memory_plot_, series(memory_), "Memory");
    assign(disk_plot_, series(disk_), "Disk");
    assign(network_plot_, series(network_, scale / 100), "Network");
    assign(traffic_scale_, scale, "TrafficScale");
}

}