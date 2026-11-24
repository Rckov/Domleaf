#include "../Examples/Command/Model.hpp"
#include "../Examples/Condition/Model.hpp"
#include "../Examples/Dispatch/Model.hpp"
#include "../Examples/Focus/Model.hpp"
#include "../Examples/Input/Model.hpp"
#include "../Examples/Moire/Model.hpp"
#include "../Examples/Palette/Model.hpp"
#include "../Examples/Selection/Model.hpp"
#include "../Examples/Tabs/Model.hpp"
#include "../Examples/Tree/Model.hpp"

#include <iostream>

namespace {

template<class T>
domleaf::ModelPtr create_model(domleaf::Application& app) {
    return std::make_shared<T>(app);
}

struct Example {
    std::string name;
    std::string tag;
    domleaf::ModelPtr (*create)(domleaf::Application&);
    std::string stylesheet = "Views/Demos.css";
};

const Example examples[] = {
    {"Palette", "demo-palette", create_model<PaletteModel>, "Examples/Palette/Demos.css"},
    {"Moire", "demo-moire", create_model<MoireModel>, "Examples/Moire/Demos.css"},
    {"Input", "demo-input", create_model<InputModel>},
    {"Condition", "demo-condition", create_model<ConditionModel>},
    {"Command", "demo-command", create_model<CommandModel>},
    {"Selection", "demo-selection", create_model<SelectionModel>},
    {"Tabs", "demo-tabs", create_model<TabsModel>},
    {"Focus", "demo-focus", create_model<FocusModel>},
    {"Dispatch", "demo-dispatch", create_model<DispatchModel>},
    {"Tree", "demo-tree", create_model<TreeModel>},
};

int run(const Example& example) {
    const std::string page =
        "<!doctype html><html lang='ru'><head><meta charset='utf-8'>"
        "<link rel='component' href='Examples/" + example.name + "/Demo.html'>"
        "<link rel='stylesheet' href='" + example.stylesheet + "'>"
        "<style>body { font: 16px 'Segoe UI', sans-serif; padding: 24px; }</style>"
        "</head><body><main class='demo'><" + example.tag + "></" + example.tag + "></main></body></html>";

    bool reported = false;
    domleaf::Application app([&page](std::string_view uri) -> std::optional<std::string> {
        if (uri == "memory:/Preview.html") return page;
        return domleaf::load_embedded_resource(uri);
    });
    app.on_problem([&reported](std::string_view message) {
        std::cerr << message << '\n';
        reported = true;
    });
    auto model = example.create(app);
    app.add_component(example.tag, [model](const domleaf::Application::Attributes&) { return model; });
    app.show("memory:/Preview.html", model, {.title = "Domleaf | " + example.name, .width = 760, .height = 480});
    app.run();
    return reported ? 1 : 0;
}

}

int main(int argc, char** argv) {
    try {
        const std::string_view name = argc == 1 ? "Palette" : argv[1];
        for (const auto& example : examples) {
            if (argc <= 2 && example.name == name) return run(example);
        }
        std::cerr << "Choose an example:";
        for (const auto& example : examples) std::cerr << ' ' << example.name;
        std::cerr << '\n';
        return 2;
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
