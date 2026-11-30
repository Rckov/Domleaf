#pragma once

#include <domleaf/list_model.hpp>

class Palette final : public domleaf::ObservableModel {
public:
    Palette(domleaf::Application& app, std::string name, std::string paper,
            std::string ink, std::string accent) : ObservableModel(app) {
        define_computed("Name", [name] { return name; });
        define_computed("Paper", [paper] { return paper; });
        define_computed("Ink", [ink] { return ink; });
        define_computed("Accent", [accent] { return accent; });
    }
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

class PaletteModel final : public domleaf::ObservableModel {
public:
    explicit PaletteModel(domleaf::Application& app) : ObservableModel(app) {
        auto items = std::make_shared<domleaf::ListModel<std::shared_ptr<Palette>>>(app, std::vector<std::shared_ptr<Palette>>{
        std::make_shared<Palette>(app, "Ирис", "#cec1ff", "#241b39", "#7454ae"),
        std::make_shared<Palette>(app, "Киноварь", "#ffb389", "#3a201c", "#bb4227"),
        std::make_shared<Palette>(app, "Шалфей", "#c3d9ac", "#243727", "#57815d")
    });
        define_computed("Items", [items] { return items; });
        define_computed("Angles", [angles = std::make_shared<PosterAngles>()] { return angles; });
        define_property<std::shared_ptr<Palette>>("Selected", items->snapshot().front());
        define_property<std::string>("Mode", "orbit");
        auto playing = define_property<bool>("Playing", false);
        define_command("TogglePlayback", [playing](const domleaf::Value&) { playing.set(!playing.get()); });
    }

};