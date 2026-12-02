#include <domleaf/observable_model.hpp>
#include <windows.h>
#include <cstdlib>
#include <filesystem>
#include <stdexcept>

namespace {
class MainViewModel final : public domleaf::ObservableModel {
public:
    explicit MainViewModel(domleaf::Application& application)
        : ObservableModel(application) {
        auto count = define_property<int>("Count", 0);
        define_command("Increment", [count](const domleaf::Value&) {
            count.set(count.get() + 1);
        });
    }
};
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    try {
        domleaf::Application application;
        auto model = std::make_shared<MainViewModel>(application);
        wchar_t* executable = nullptr;
        if (_get_wpgmptr(&executable) != 0) {
            throw std::runtime_error("Cannot locate the application icon.");
        }
        auto icon = std::filesystem::path(executable).replace_filename("DomleafApp.ico").u8string();
        application.open_window({
            .page = "memory:/Views/MainView.html",
            .data_context = model,
            .title = "Domleaf App",
            .client_size = {400, 260},
            .icon_path = std::string(icon.begin(), icon.end()),
        });
        application.run();
        return 0;
    } catch (const std::exception& error) {
        MessageBoxA(nullptr, error.what(), "Domleaf App", MB_OK | MB_ICONERROR);
        return 1;
    }
}
