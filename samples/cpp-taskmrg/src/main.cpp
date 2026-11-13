#include "task_manager.hpp"

#include "services/resources.hpp"

#include <winrt/base.h>

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    try {
        const auto directory = taskmgr::executable_directory();
        taskmgr::Resources resources(directory);
        domleaf::Application app([&resources](std::string_view uri) { return resources.load(uri); });
        app.on_problem([](std::string_view message) {
            OutputDebugStringW((taskmgr::wide(message) + L"\n").c_str());
        });
        taskmgr::TaskManager task_manager(app, resources);
        task_manager.run(directory);
        return 0;
    } catch (const winrt::hresult_error& error) {
        MessageBoxW(nullptr, error.message().c_str(), L"Taskmgr", MB_OK | MB_ICONERROR);
    } catch (const std::exception& error) {
        MessageBoxA(nullptr, error.what(), "Taskmgr", MB_OK | MB_ICONERROR);
    }
    return 1;
}