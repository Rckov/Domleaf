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

#include <algorithm>
#include <cctype>
#include <format>
#include <iostream>

namespace {

constexpr std::string_view preview_uri = "memory:/Preview.html";

template<class T>
domleaf::ModelPtr create_model(domleaf::Application& app) {
    return std::make_shared<T>(app);
}

struct Example {
    std::string_view name;
    domleaf::ModelPtr (*create)(domleaf::Application&);
    std::string_view stylesheet = "Views/Demos.css";
};

constexpr Example examples[] = {
    {"Palette", create_model<PaletteModel>, "Examples/Palette/Demos.css"},
    {"Moire", create_model<MoireModel>, "Examples/Moire/Demos.css"},
    {"Input", create_model<InputModel>},
    {"Condition", create_model<ConditionModel>},
    {"Command", create_model<CommandModel>},
    {"Selection", create_model<SelectionModel>},
    {"Tabs", create_model<TabsModel>},
    {"Focus", create_model<FocusModel>},
    {"Dispatch", create_model<DispatchModel>},
    {"Tree", create_model<TreeModel>},
};

int run(const Example& example) {
    std::string id(example.name);
    std::ranges::transform(id, id.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    const std::string tag = "demo-" + id;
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
    auto diagnostic_connection = app.on_diagnostic([&reported](const domleaf::Diagnostic& diagnostic) {
        std::cerr << diagnostic.message << '\n';
        reported = true;
    });
    app.add_converter(id + "Text", [](const domleaf::Value& caption) { return caption; });
    auto model = example.create(app);
    app.add_component(tag, [model](const domleaf::Application::Attributes&) { return model; });
    app.open_window({
        .page = std::string(preview_uri),
        .data_context = model,
        .title = std::format("Domleaf | {}", example.name),
        .client_size = {760, 480},
    });
    app.run();
    return reported ? 1 : 0;
}

}

int main(int argc, char** argv) {
    try {
        const std::string_view name = argc == 1 ? "Palette" : argv[1];
        const auto selected = std::ranges::find(examples, name, &Example::name);
        if (argc <= 2 && selected != std::end(examples)) {
            return run(*selected);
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