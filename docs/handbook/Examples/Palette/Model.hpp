#pragma once

#include <domleaf/property_model.hpp>

class Palette final : public domleaf::PropertyModel {
public:
    Palette(domleaf::Application& app, std::string name, std::string paper,
            std::string ink, std::string accent) : PropertyModel(app) {
        bind_read_only("Name", [name] { return name; });
        bind_read_only("Paper", [paper] { return paper; });
        bind_read_only("Ink", [ink] { return ink; });
        bind_read_only("Accent", [accent] { return accent; });
    }
};

class PaletteList final : public domleaf::Model {
public:
    explicit PaletteList(domleaf::Application& app) : palettes{
        std::make_shared<Palette>(app, "Ирис", "#cec1ff", "#241b39", "#7454ae"),
        std::make_shared<Palette>(app, "Киноварь", "#ffb389", "#3a201c", "#bb4227"),
        std::make_shared<Palette>(app, "Шалфей", "#c3d9ac", "#243727", "#57815d")
    } {}

    std::optional<std::size_t> size() const override { return palettes.size(); }
    domleaf::Value at(std::size_t index) const override { return palettes.at(index); }

    const std::vector<std::shared_ptr<Palette>> palettes;
};

class PosterAngles final : public domleaf::Model {
public:
    std::optional<std::size_t> size() const override { return count; }

    domleaf::Value at(std::size_t index) const override {
        if (index >= count) {
            throw std::out_of_range("Poster angle index");
        }
        return std::to_string(index * 10) + "deg";
    }

private:
    static constexpr std::size_t count = 18;
};

class PaletteModel final : public domleaf::PropertyModel {
public:
    explicit PaletteModel(domleaf::Application& app) : PropertyModel(app) {
        auto items = std::make_shared<PaletteList>(app);
        selected_ = items->palettes.front();
        bind_read_only("Items", [items] { return items; });
        bind_read_only("Angles", [angles = std::make_shared<PosterAngles>()] { return angles; });
        bind("Selected", selected_);
        bind("Mode", mode_);
        bind("Playing", playing_);
        bind_command("HandlePlaybackKey", [this](const domleaf::Value&, domleaf::DomEvent& event) {
            constexpr std::uint32_t lock_modifiers = 16 | 32;
            if (event.is_composing || (event.modifiers & ~lock_modifiers) != 0
                || (event.key != "Enter" && event.key != " ")) {
                return;
            }

            event.prevent_default();
            if (!event.repeat) {
                set("Playing", !playing_);
            }
        });
    }

private:
    std::shared_ptr<Palette> selected_;
    std::string mode_ = "orbit";
    bool playing_ = false;
};