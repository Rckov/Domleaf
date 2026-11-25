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

#include <format>
#include <iostream>

namespace {

constexpr std::string_view preview_uri = "memory:/Preview.html";

template<class T>
domleaf::ModelPtr create_model(domleaf::Application& app) {
    return std::make_shared<T>(app);
}

struct Example {
    std::string name;
    std::string id;
    domleaf::ModelPtr (*create)(domleaf::Application&);
    std::string stylesheet = "Views/Demos.css";
};

const Example examples[] = {
    {"Palette", "palette", create_model<PaletteModel>, "Examples/Palette/Demos.css"},
    {"Moire", "moire", create_model<MoireModel>, "Examples/Moire/Demos.css"},
    {"Input", "input", create_model<InputModel>},
    {"Condition", "condition", create_model<ConditionModel>},
    {"Command", "command", create_model<CommandModel>},
    {"Selection", "selection", create_model<SelectionModel>},
    {"Tabs", "tabs", create_model<TabsModel>},
    {"Focus", "focus", create_model<FocusModel>},
    {"Dispatch", "dispatch", create_model<DispatchModel>},
    {"Tree", "tree", create_model<TreeModel>},
};

int run(const Example& example) {
    const std::string tag = "demo-" + example.id;
    const auto page = std::format(R"(<!doctype html>
<html lang="ru">
<head>
    <meta charset="utf-8">
    <link rel="component" href="Examples/{0}/Demo.html">
    <link rel="stylesheet" href="{1}">
    <style>
        body {{
            font: 16px 'Segoe UI', sans-serif;
            padding: 24px;
        }}
    </style>
</head>
<body>
    <main class="demo"><{2}></{2}></main>
</body>
</html>)", example.name, example.stylesheet, tag);

    bool reported = false;
    domleaf::Application app([&page](std::string_view uri) -> std::optional<std::string> {
        if (uri == preview_uri) {
            return page;
        }
        return domleaf::load_embedded_resource(uri);
    });
    app.on_problem([&reported](std::string_view message) {
        std::cerr << message << '\n';
        reported = true;
    });
    app.add_converter(example.id + "Text", [](const domleaf::Value& caption) { return caption; });
    auto model = example.create(app);
    app.add_component(tag, [model](const domleaf::Application::Attributes&) { return model; });
    app.show(preview_uri, model, {
        .title = "Domleaf | " + example.name,
        .width = 760,
        .height = 480,
    });
    app.run();
    return reported ? 1 : 0;
}

}

int main(int argc, char** argv) {
    try {
        const std::string_view name = argc == 1 ? "Palette" : argv[1];
        if (argc <= 2) {
            for (const auto& example : examples) {
                if (example.name == name) {
                    return run(example);
                }
            }
        }
        std::cerr << "Choose an example:";
        for (const auto& example : examples) {
            std::cerr << ' ' << example.name;
        }
        std::cerr << '\n';
        return 2;
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}