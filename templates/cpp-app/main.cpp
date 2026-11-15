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

}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    try {
        domleaf::Application app;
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