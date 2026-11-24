#pragma once

#include <domleaf/property_model.hpp>

class ProjectEntries final : public domleaf::Model {
public:
    explicit ProjectEntries(std::vector<domleaf::ModelPtr> entries)
        : entries_(std::move(entries)) {}

    std::optional<std::size_t> size() const override { return entries_.size(); }
    domleaf::Value at(std::size_t index) const override { return entries_.at(index); }

private:
    std::vector<domleaf::ModelPtr> entries_;
};

class ProjectEntry final : public domleaf::PropertyModel {
public:
    ProjectEntry(domleaf::Application& app, std::string path, std::string kind,
                 std::vector<domleaf::ModelPtr> children) : PropertyModel(app) {
        const auto slash = path.rfind('/');
        bind_read_only("Name", [name = slash == path.npos ? path : path.substr(slash + 1)] { return name; });
        bind_read_only("Path", [path = std::move(path)] { return path; });
        bind_read_only("Kind", [kind = std::move(kind)] { return kind; });
        bind_read_only("Children", [items = std::make_shared<ProjectEntries>(std::move(children))] {
            return items;
        });
    }
};

class TreeModel final : public domleaf::PropertyModel {
public:
    explicit TreeModel(domleaf::Application& app) : PropertyModel(app) {
        auto entry = [&app](std::string path, std::string kind, std::vector<domleaf::ModelPtr> children = {}) {
            return std::make_shared<ProjectEntry>(app, std::move(path), std::move(kind), std::move(children));
        };
        auto views = entry("Views", "Каталог", {
            entry("Views/MainView.html", "HTML"), entry("Views/MainView.css", "CSS")
        });
        std::vector<domleaf::ModelPtr> roots{
            views,
            entry("ViewModels", "Каталог", {entry("ViewModels/MainViewModel.cs", "C#")}),
            entry("Program.cs", "C#")
        };
        selected_ = views;
        bind_read_only("Roots", [items = std::make_shared<ProjectEntries>(std::move(roots))] { return items; });
        bind("Selected", selected_);
    }

private:
    std::shared_ptr<ProjectEntry> selected_;
};
