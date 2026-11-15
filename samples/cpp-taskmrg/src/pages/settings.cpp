#include "settings.hpp"

#include "services/windows.hpp"

namespace taskmgr {
namespace {

Row preferences_model(const Preferences& preferences) {
    return record({
        {"Language", preferences.language},
        {"Theme", preferences.theme},
        {"Interval", std::int64_t(preferences.interval)},
        {"BitRates", preferences.bit_rates},
    });
}

}

Settings::Settings(domleaf::Application& app, Resources& resources, std::shared_ptr<Strings> strings,
                   Preferences preferences, Changed changed)
    : Page(app), resources_(resources), strings_(std::move(strings)),
      preferences_(std::move(preferences)), changed_(std::move(changed)),
      preferences_model_(preferences_model(preferences_)) {
    strings_->load(preferences_.language);
    bind_read_only("Strings", [this] { return strings_; });
    bind_read_only("Host", [host = computer_name()] { return host; });
    bind_read_only("Platform", [platform = windows_version()] { return platform; });
    bind_read_only("Version", [] { return std::string(TASKMGR_VERSION); });
    expose("Preferences", preferences_model_);
    bind_command("SetLanguage", [this](const Value& value) {
        auto next = preferences_;
        next.language = string(value);
        change(std::move(next));
    });
    bind_command("SetTheme", [this](const Value& value) {
        auto next = preferences_;
        next.theme = string(value);
        change(std::move(next));
    });
    bind_command("SetInterval", [this](const Value& value) {
        auto next = preferences_;
        next.interval = static_cast<int>(std::get<std::int64_t>(value));
        change(std::move(next));
    });
    bind_command("SetBitRates", [this](const Value& value) {
        auto next = preferences_;
        next.bit_rates = std::get<bool>(value);
        change(std::move(next));
    });
}

void Settings::change(Preferences next) {
    const bool language_changed = preferences_.language != next.language;
    if (language_changed) {
        strings_->load(next.language);
    }
    resources_.save_settings(next);
    preferences_ = std::move(next);
    assign(preferences_model_, preferences_model(preferences_), "Preferences");
    changed_(language_changed);
}

}