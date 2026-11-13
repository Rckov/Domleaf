#include <domleaf/property_model.hpp>
#include <windows.h>

namespace {

class Greeting final : public domleaf::PropertyModel {
public:
    explicit Greeting(domleaf::Application& app) : PropertyModel(app) {
        bind("Name", name_);
    }

private:
    std::string name_ = "World";
};

std::optional<std::string> load_view(HINSTANCE instance, std::string_view uri) {
    const wchar_t* name;
    if (uri == "memory:/Views/MainView.html") {
        name = L"MAIN_VIEW_HTML";
    } else if (uri == "memory:/Views/MainView.css") {
        name = L"MAIN_VIEW_CSS";
    } else {
        return std::nullopt;
    }

    const HRSRC resource = FindResourceW(instance, name, RT_RCDATA);
    if (resource) {
        const HGLOBAL loaded = LoadResource(instance, resource);
        if (const auto* bytes = static_cast<const char*>(LockResource(loaded))) {
            return std::string(bytes, SizeofResource(instance, resource));
        }
    }
    throw std::runtime_error("Cannot load an embedded view.");
}

}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE, PWSTR, int) {
    try {
        domleaf::Application app([instance](std::string_view uri) { return load_view(instance, uri); });
        app.show("memory:/Views/MainView.html", std::make_shared<Greeting>(app), {
            .title = "Domleaf App",
            .width = 720,
            .height = 480,
        });
        app.run();
        return 0;
    } catch (const std::exception& error) {
        MessageBoxA(nullptr, error.what(), "Domleaf App", MB_OK | MB_ICONERROR);
        return 1;
    }
}