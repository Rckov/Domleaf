#pragma once

#include <domleaf/list_model.hpp>

class ProjectEntry final : public domleaf::ObservableModel {
public:
    ProjectEntry(domleaf::Application& app, std::string path, std::string kind,
                 std::vector<domleaf::ModelPtr> children) : ObservableModel(app) {
        const auto slash = path.rfind('/');
        auto name = slash == path.npos ? path : path.substr(slash + 1);
        define_computed("Name", [name = std::move(name)] { return name; });
        define_computed("Path", [path = std::move(path)] { return path; });
        define_computed("Kind", [kind = std::move(kind)] { return kind; });
        auto entries = std::make_shared<domleaf::ListModel<domleaf::ModelPtr>>(app, std::move(children));
        define_computed("Children", [entries] { return entries; });
    }
};

class TreeModel final : public domleaf::ObservableModel {
public:
    explicit TreeModel(domleaf::Application& app) : ObservableModel(app) {
        auto entry = [&app](std::string path, std::string kind,
                            std::vector<domleaf::ModelPtr> children = {}) {
            return std::make_shared<ProjectEntry>(app, std::move(path), std::move(kind), std::move(children));
        };
        auto views = entry("Views", "Каталог", {
            entry("Views/MainView.html", "HTML"),
            entry("Views/MainView.css", "CSS")
        });
        std::vector<domleaf::ModelPtr> roots{
            views,
            entry("ViewModels", "Каталог", {entry("ViewModels/MainViewModel.cs", "C#")}),
            entry("Program.cs", "C#")
        };
        auto entries = std::make_shared<domleaf::ListModel<domleaf::ModelPtr>>(app, std::move(roots));
        define_computed("Roots", [entries] { return entries; });
        define_property<std::shared_ptr<ProjectEntry>>("Selected", views);
    }

};
