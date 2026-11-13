#include "services/resources.hpp"
#include "services/windows.hpp"

#include <algorithm>
#include <array>
#include <format>

namespace taskmgr {
namespace {

constexpr std::string_view missing = "—";
constexpr double kilo = 1024;
constexpr double mega = kilo * kilo;
constexpr double giga = mega * kilo;
constexpr double tera = giga * kilo;

std::string rate(const Strings& strings, double bytes) {
    const bool small = bytes < mega;
    return strings.format(bytes / (small ? kilo : mega), 1) + " " +
           strings.lookup(small ? "UnitKBs" : "UnitMBs");
}

Value translated(const Strings& strings, const Value& value, std::string_view prefix) {
    if (std::holds_alternative<std::monostate>(value)) {
        return std::string(missing);
    }
    const auto key = std::string(prefix) + std::string(string(value));
    return strings.lookup(key);
}

domleaf::Application::Converter heat(std::array<double, 5> levels) {
    return [levels](const Value& value) -> Value {
        const auto sample = number(value);
        return sample ? static_cast<std::int64_t>(std::ranges::upper_bound(levels, *sample) - levels.begin()) : 0;
    };
}

}

void add_converters(domleaf::Application& app, Resources& resources, const Strings& strings, const Preferences& settings) {
    app.add_converter("icon", [&resources](const Value& value) -> Value {
        const auto* path = std::get_if<std::string>(&value);
        return resources.process_icon(path ? std::optional<std::string_view>(*path) : std::nullopt);
    });
    app.add_converter("count", [&strings](const Value& value) -> Value {
        const auto count = number(value);
        return count ? strings.format(*count, 0, true) : std::string(missing);
    });
    app.add_converter("percent", [&strings](const Value& value) -> Value {
        const auto percent = number(value);
        return percent ? strings.format(*percent, *percent < 10 ? 1 : 0) + "%" : std::string(missing);
    });
    app.add_converter("size", [&strings](const Value& value) -> Value {
        const auto bytes = number(value);
        if (!bytes) {
            return std::string(missing);
        }
        if (*bytes >= tera) {
            return strings.format(*bytes / tera, 1) + " " + strings.lookup("UnitTB");
        }
        if (*bytes >= giga) {
            return strings.format(*bytes / giga, 1) + " " + strings.lookup("UnitGB");
        }
        if (*bytes >= mega) {
            return strings.format(*bytes / mega, 0) + " " + strings.lookup("UnitMB");
        }
        return strings.format(*bytes / kilo, 0) + " " + strings.lookup("UnitKB");
    });
    app.add_converter("rate", [&strings](const Value& value) -> Value {
        const auto bytes = number(value);
        return bytes ? rate(strings, *bytes) : std::string(missing);
    });
    app.add_converter("networkRate", [&strings, &settings](const Value& value) -> Value {
        const auto bytes = number(value);
        if (!bytes) {
            return std::string(missing);
        }
        if (!settings.bit_rates) {
            return rate(strings, *bytes);
        }
        const double bits = *bytes * 8;
        if (bits >= 1e9) {
            return strings.format(bits / 1e9, 1) + " " + strings.lookup("UnitGbps");
        }
        if (bits >= 1e6) {
            return strings.format(bits / 1e6, 1) + " " + strings.lookup("UnitMbps");
        }
        return strings.format(bits / 1e3, 0) + " " + strings.lookup("UnitKbps");
    });
    app.add_converter("frequency", [&strings](const Value& value) -> Value {
        const auto mhz = number(value);
        return mhz ? strings.format(*mhz / 1000, 2) + " " + strings.lookup("UnitGHz") : std::string(missing);
    });
    app.add_converter("duration", [](const Value& value) -> Value {
        if (const auto* seconds = std::get_if<std::int64_t>(&value)) {
            return std::format("{}:{:02}:{:02}", *seconds / 3600, *seconds / 60 % 60, *seconds % 60);
        }
        return std::string(missing);
    });
    app.add_converter("uptime", [&strings](const Value& value) -> Value {
        const auto* seconds = std::get_if<std::int64_t>(&value);
        if (!seconds) {
            return std::string{};
        }
        auto clock = std::format("{}{} {}{}", *seconds / 3600 % 24, strings.lookup("UnitHour"),
                                 *seconds / 60 % 60, strings.lookup("UnitMinute"));
        if (*seconds >= 86400) {
            return std::format("{}{} {}", *seconds / 86400, strings.lookup("UnitDay"), clock);
        }
        return clock;
    });
    app.add_converter("text", [](const Value& value) -> Value {
        const auto* message = std::get_if<std::string>(&value);
        return message ? *message : std::string(missing);
    });
    app.add_converter("plot", [](const Value& value) -> Value {
        std::string plot;
        const auto& series = items(value).values();
        for (std::size_t index = 0; index < series.size(); ++index) {
            const double top = 100 - std::clamp(number(series[index]).value_or(0), 1.5, 100.0);
            auto point = std::format("{:.2f}", top);
            point.erase(point.find_last_not_of('0') + 1);
            if (point.back() == '.') {
                point.pop_back();
            }
            std::format_to(std::back_inserter(plot), "M{} 100V{}h0.7V100Z", index, point);
        }
        return plot;
    });
    app.add_converter("pid", [&strings](const Value& value) -> Value {
        const auto pid = number(value);
        return pid && *pid > 0 ? strings.format(*pid, 0, true) : std::string{};
    });
    app.add_converter("initial", [](const Value& value) -> Value {
        const auto* name = std::get_if<std::string>(&value);
        if (!name || name->empty()) {
            return std::string{};
        }
        auto letters = wide(*name);
        const std::size_t length = letters.front() >= 0xd800 && letters.front() <= 0xdbff ? 2 : 1;
        letters.resize(length);
        return utf8(folded(utf8(letters)));
    });
    app.add_converter("avatar", [](const Value& value) -> Value {
        const auto* name = std::get_if<std::string>(&value);
        if (!name || name->empty()) {
            return std::int64_t{0};
        }
        const auto letters = wide(*name);
        return static_cast<std::int64_t>((letters.front() + letters.size()) % 6);
    });
    app.add_converter("scope", [&strings](const Value& value) { return translated(strings, value, "Scope"); });
    app.add_converter("session", [&strings](const Value& value) { return translated(strings, value, "Session"); });
    app.add_converter("service", [&strings](const Value& value) { return translated(strings, value, "State"); });
    app.add_converter("sessionTone", [](const Value& value) -> Value {
        const auto* state = std::get_if<std::string>(&value);
        return std::string(state && *state == "Active" ? "running" : "idle");
    });
    app.add_converter("serviceTone", [](const Value& value) -> Value {
        const auto* state = std::get_if<std::string>(&value);
        if (state && *state == "Running") {
            return std::string("running");
        }
        return std::string(!state || *state == "Stopped" || *state == "Paused" ? "idle" : "pending");
    });
    app.add_converter("cpuHeat", heat({0.5, 2, 5, 15, 40}));
    app.add_converter("memoryHeat", heat({50e6, 150e6, 400e6, 1e9, 2e9}));
    app.add_converter("diskHeat", heat({100e3, 500e3, 2e6, 8e6, 25e6}));
}

}