#include <domleaf/application.hpp>
#include <domleaf/list_model.hpp>
#include <domleaf/observable_model.hpp>
#include <utility>

using namespace domleaf;

// sample: SelectedSample
struct Roles : ObservableModel {
    explicit Roles(Application& app) : ObservableModel(app) {
        define_property<std::string>("SelectedSample", "reader");
    }
};
// end sample

// sample: Files
struct FileEntry : ObservableModel {
    FileEntry(Application& app, std::string name, std::vector<ModelPtr> children = {})
        : ObservableModel(app) {
        define_property<std::string>("Name", std::move(name));
        auto items = std::make_shared<ListModel<ModelPtr>>(app, std::move(children));
        define_computed("Children", [items] { return items; });
    }
};

struct FilesModel : ObservableModel {
    explicit FilesModel(Application& app) : ObservableModel(app) {
        std::vector<ModelPtr> pages{std::make_shared<FileEntry>(app, "Handbook.html"),
                                    std::make_shared<FileEntry>(app, "Handbook.css")};
        std::vector<ModelPtr> translations{std::make_shared<FileEntry>(app, "Articles.json"),
                                           std::make_shared<FileEntry>(app, "Ui.json")};
        std::vector<ModelPtr> roots{std::make_shared<FileEntry>(app, "Views", std::move(pages)),
                                    std::make_shared<FileEntry>(app, "Localization", std::move(translations)),
                                    std::make_shared<FileEntry>(app, "Program.cs")};
        auto files = std::make_shared<ListModel<ModelPtr>>(app, std::move(roots));
        define_computed("Files", [files] { return files; });
    }
};
// end sample

// sample: RestoreName
struct Project : ObservableModel {
    explicit Project(Application& app) : ObservableModel(app) {
        auto title = define_property<std::string>("ProjectTitle", "Release plan");
        reset = define_command("ResetTitleCommand",
            [this, title](const Value&) {
                title.set("Release plan");
                invalidate_command(reset);
            },
            [title](const Value&) { return title.get() != "Release plan"; });
    }

    void set(std::string_view name, const Value& value) override {
        ObservableModel::set(name, value);
        if (name == "ProjectTitle") invalidate_command(reset);
    }

    std::shared_ptr<Command> reset;
};
// end sample

Window open_view(Application& app, ModelPtr view) {
    // sample: OpenWindow
    auto window = app.open_window({
        .page = "memory:/Views/Handbook.html", .data_context = view,
        .title = "Domleaf Handbook", .client_size = {1200, 820},
        .min_client_size = {720, 480}, .chrome = WindowChrome::custom
    });
    // end sample
    return window;
}

// sample: Question
Operation ask(const Window& window, std::string question, Completion<MessageResult> complete) {
    return window.dialogs().show_message({
        .title = "Domleaf Handbook",
        .text = std::move(question),
        .buttons = MessageButtons::yes_no_cancel,
        .default_button = MessageResult::no
    }, std::move(complete));
}
// end sample

// sample: Startup
void run_handbook(Application& app, ModelPtr view) {
    auto window = open_view(app, view);
    app.run();
}
// end sample
