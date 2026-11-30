#include <domleaf/observable_model.hpp>
#include <windows.h>
#include <array>
#include <format>

namespace {
using namespace domleaf;

std::vector<std::uint8_t> read_document(Stream& input) {
    std::vector<std::uint8_t> bytes;
    std::array<std::uint8_t, 16384> chunk;
    while (auto count = input.read(chunk)) {
        if (bytes.size() + count > 1024 * 1024) {
            throw std::length_error("Choose a file of at most 1 MiB.");
        }
        bytes.insert(bytes.end(), chunk.begin(), chunk.begin() + count);
    }
    return bytes;
}

class Greeting final : public ObservableModel {
public:
    Greeting(Application& app, std::optional<Window>& window)
        : ObservableModel(app), app_(app), window_(window), status_(define_property<std::string>("Status", "")) {
        define_property<std::string>("Name", "World");
        define_command("ChooseFolder", [this](const Value&) {
            window_->dialogs().open_folders({}, receive<std::vector<StorageFolder>>([this](auto folders) {
                if (!folders.empty()) status_.set(folders.front().name());
            }));
        });
        define_command("OpenDocument", [this](const Value&) {
            window_->dialogs().open_files({}, receive<std::vector<StorageFile>>([this](auto files) {
                if (files.empty()) return;
                auto file = files.front();
                file.open_read(receive<Stream>([this, file](Stream stream) {
                    contents_ = read_document(stream);
                    file_ = file;
                    status_.set(std::format("{} ({} bytes)", file.name(), contents_.size()));
                }));
            }));
        });
        define_command("SaveCopy", [this](const Value&) {
            if (!file_) { status_.set("Open a file first."); return; }
            window_->dialogs().save_file({.suggested_file_name = file_->name()},
                receive<std::optional<StorageFile>>([this, bytes = contents_](auto file) {
                    if (!file) return;
                    file->open_write(StorageWriteMode::replace, receive<Stream>([this, bytes, name = file->name()](Stream output) {
                        output.write(bytes);
                        output.flush();
                        status_.set("Saved " + name);
                    }));
                }));
        });
        define_command("RevealDocument", [this](const Value&) {
            if (!file_) { status_.set("Open a file first."); return; }
            app_.desktop().reveal(*file_, receive<RevealResult>([this](RevealResult result) {
                status_.set(result == RevealResult::container_opened ? "Opened folder" : "Requested file selection");
            }));
        });
        define_command("OpenWebsite", [this](const Value&) {
            app_.desktop().open_uri("https://example.org/", receive<void>([](std::monostate) {}));
        });
        define_command("ReadClipboard", [this](const Value&) {
            window_->clipboard().get_text(receive<std::optional<std::string>>([this](auto text) { status_.set(text.value_or("No text available.")); }));
        });
        define_command("CopyStatus", [this](const Value&) {
            window_->clipboard().set_text(status_.get(), receive<void>([](std::monostate) {}));
        });
    }

    void title() {
        const auto prefs = app_.preferences().current();
        const auto size = window_->client_size();
        std::string_view theme = "unspecified";
        if (prefs.theme == PlatformTheme::dark) theme = "dark";
        if (prefs.theme == PlatformTheme::light) theme = "light";
        std::string_view motion = "unknown";
        if (prefs.reduced_motion) motion = *prefs.reduced_motion ? "on" : "off";
        window_->set_title(std::format("Domleaf | {:.0f} px | {} | reduced motion {}", size ? size->width : 0, theme, motion));
    }
    void closing(ClosingEventArgs& args) {
        if (!file_) return;
        auto decision = std::make_shared<CloseDeferral>(args.get_deferral());
        window_->dialogs().show_message({.text = "Close this document?", .buttons = MessageButtons::yes_no},
            [this, decision](Result<MessageResult> result) {
                if (std::holds_alternative<CancellationReason>(result)) return;
                if (auto* error = std::get_if<Error>(&result)) status_.set(error->what());
                if (std::get_if<MessageResult>(&result) == nullptr || std::get<MessageResult>(result) != MessageResult::yes)
                    decision->cancel_close();
                decision->complete();
            });
    }
    void report(const Diagnostic& diagnostic) { status_.set(diagnostic.message); }
private:
    template<class T, class F>
    Completion<T> receive(F fn) {
        return [this, fn = std::move(fn)](Result<T> result) {
            try {
                if (auto* error = std::get_if<Error>(&result)) status_.set(error->what());
                else if (result.index() == 0) fn(std::get<0>(std::move(result)));
            } catch (const std::exception& error) { status_.set(error.what()); }
        };
    }
    Application& app_;
    std::optional<Window>& window_;
    Property<std::string> status_;
    std::optional<StorageFile> file_;
    std::vector<std::uint8_t> contents_;
};
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    try {
        domleaf::Application app;
        std::optional<domleaf::Window> window;
        auto model = std::make_shared<Greeting>(app, window);
        auto diagnostics = app.on_diagnostic([&](const auto& problem) { model->report(problem); });
        window = app.open_window({.page = "memory:/Views/MainView.html", .data_context = model,
            .title = "Domleaf App", .client_size = {720, 480}});
        auto opened = window->on_opened([&] { model->title(); });
        auto resized = window->on_size_changed([&](auto, auto) { model->title(); });
        auto preferences = app.preferences().on_changed([&](auto) { model->title(); });
        auto closing = window->on_closing([&](auto& args) { model->closing(args); });
        app.run();
        resized.disconnect();
        return 0;
    } catch (const std::exception& error) {
        MessageBoxA(nullptr, error.what(), "Domleaf App", MB_OK | MB_ICONERROR);
        return 1;
    }
}
