#include "controls.hpp"
#include "model.hpp"

#include <algorithm>

namespace taskmgr {
namespace {

Row folder(std::string name, std::vector<Value> children = {}) {
    return record({{"Name", std::move(name)}, {"Children", list(std::move(children))}});
}

}

Controls::Controls(domleaf::Application& app, ModelPtr strings)
    : PropertyModel(app), app_(app) {
    std::vector<Value> colors;
    for (const auto* name : {"Red", "Green", "Blue", "Amber", "Violet"}) {
        colors.emplace_back(record({{"Name", std::string(name)}}));
    }
    color_ = std::get<ModelPtr>(colors.front());
    colors_ = list(std::move(colors));
    folders_ = list({
        folder("Documents", {folder("Reports", {folder("2025"), folder("2026")}), folder("Notes")}),
        folder("Pictures", {folder("Screenshots")}),
        folder("Music"),
    });
    remove_ = std::make_shared<domleaf::Command>([this](const Value& value) {
        remove_color(std::get<ModelPtr>(value));
    }, [this](const Value& value) {
        const auto* color = std::get_if<ModelPtr>(&value);
        const auto& colors = items(colors_).values();
        return color && colors.size() > 1 && std::ranges::find(colors, value) != colors.end();
    });

    bind_read_only("Strings", [strings = std::move(strings)] { return strings; });
    bind_read_only("Colors", [this] { return colors_; });
    bind_read_only("Folders", [this] { return folders_; });
    bind_read_only("Mode", [this]() -> const std::string& { return mode_; });
    bind_read_only("Log", [this]() -> const std::string& { return log_; });
    bind_read_only("Remove", [this] { return remove_; });
    bind_read_only("Run", [command = std::make_shared<domleaf::Command>([this](const Value& value) {
        const auto* action = std::get_if<std::string>(&value);
        set_text(log_, action ? *action : std::string{}, "Log");
    })] { return command; });
    bind_read_only("SetMode", [command = std::make_shared<domleaf::Command>([this](const Value& value) {
        if (const auto* mode = std::get_if<std::string>(&value)) {
            set_text(mode_, *mode, "Mode");
        }
    })] { return command; });
    bind_read_only("Choose", [command = std::make_shared<domleaf::Command>([this](const Value& value) {
        set_color(std::get<ModelPtr>(value));
    })] { return command; });
    bind_read_only("Locked", [command = std::make_shared<domleaf::Command>(
        [](const Value&) {}, [](const Value&) { return false; })] { return command; });

    bind("Color", color_);
    bind("Folder", folder_);
    bind("Size", size_);
    bind("Tab", tab_);
    bind("Name", name_);
    bind("Notify", notify_);
    bind("Agree", agree_);
}

void Controls::set_color(ModelPtr color) {
    if (color_ != color) {
        color_ = std::move(color);
        app_.changed(*this, "Color");
    }
}

void Controls::remove_color(const ModelPtr& color) {
    auto next = items(colors_).values();
    if (std::erase(next, Value(color)) != 0) {
        if (color_ == color) {
            set_color(std::get<ModelPtr>(next.front()));
        }
        colors_ = list(std::move(next));
        app_.changed(*this, "Colors");
        app_.changed(*remove_);
    }
}

void Controls::set_text(std::string& field, std::string value, std::string_view name) {
    if (field != value) {
        field = std::move(value);
        app_.changed(*this, name);
    }
}

}