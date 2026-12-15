#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <domleaf/application.hpp>
#include <cmath>
#include <cstdlib>
#include <functional>
#include <iostream>
#include <memory>
#include <string>
#include <string_view>
#include <thread>
#include <utility>

using namespace domleaf;

namespace {
int close_during_binding() {
    struct ViewModel final : Model {
        std::function<void()> on_read;
        Value get(std::string_view) const override {
            on_read();
            return std::string("Page");
        }
    };
    Application app([](auto) { return "<body>{Title}</body>"; });
    auto model = std::make_shared<ViewModel>();
    auto window = app.open_window({.page = "memory:/window.html", .data_context = model});
    bool closed = false;
    bool requested = false;
    model->on_read = [&] {
        if (std::exchange(requested, true)) return;
        window.request_close([&](auto result) { closed = std::get<bool>(result); });
    };
    bool opened = false;
    bool canceled = false;
    auto connection = window.on_opened([&] { opened = true; });
    window.wait_for_open([&](auto result) {
        canceled = std::get_if<CancellationReason>(&result) &&
            std::get<CancellationReason>(result) == CancellationReason::requested;
    });
    app.run();
    return closed && canceled && !opened ? 0 : 1;
}

int resize_after_restore() {
    Application app([](auto) { return "<body>Window</body>"; });
    auto window = app.open_window({
        .page = "memory:/window.html", .client_size = {560, 400}, .min_client_size = {320, 160}
    });
    int transitions = 0;
    auto opened = window.on_opened([&] { window.set_state(WindowState::minimized); });
    auto state = window.on_state_changed([&](WindowState previous, WindowState current) {
        ++transitions;
        if (previous == WindowState::normal && current == WindowState::minimized) {
            window.resize({100, 240});
            window.set_state(WindowState::normal);
        }
    });
    auto size = window.on_size_changed([&](Size, Size current) {
        if (window.state() == WindowState::normal &&
            std::abs(current.width - 320) < 1 && std::abs(current.height - 240) < 1) app.quit();
    });
    app.run();
    return transitions == 2 ? 0 : 1;
}

HWND wait_for_dialog(const wchar_t* title) {
    for (int i = 0; i < 500; ++i) {
        HWND dialog = FindWindowW(nullptr, title);
        DWORD pid = 0;
        if (dialog && GetWindowThreadProcessId(dialog, &pid) && pid == GetCurrentProcessId()
            && IsWindowVisible(dialog) && GetWindow(dialog, GW_OWNER)) return dialog;
        Sleep(20);
    }
    std::wcerr << L"Dialog did not open: " << title << std::endl;
    std::exit(1);
}

int cancel_picker() {
    Application app([](auto) { return "<body>Owner</body>"; });
    auto window = app.open_window({.page = "memory:/owner.html", .title = "Test owner"});
    std::thread driver;
    bool canceled = false;
    bool answered = false;
    auto opened = window.on_opened([&] {
        auto picker = window.dialogs().open_files({.title = "Pick a test file"}, [&](auto result) {
            canceled = std::get<CancellationReason>(result) == CancellationReason::requested;
        });
        window.dialogs().show_message({"Next question", "Continue?", MessageButtons::ok_cancel},
            [&](auto result) {
                answered = canceled && std::get<MessageResult>(result) == MessageResult::cancel
                    && IsWindowEnabled(FindWindowW(nullptr, L"Test owner"));
                app.quit();
            });
        driver = std::thread([picker = std::move(picker)] {
            wait_for_dialog(L"Pick a test file");
            picker.cancel();
            PostMessageW(wait_for_dialog(L"Next question"), WM_CLOSE, 0, 0);
        });
    });
    app.run();
    if (driver.joinable()) driver.join();
    return answered ? 0 : 1;
}
}

// The picker runs on a separate STA. Start the entire child on an isolated desktop.
int wmain(int argc, wchar_t** argv) {
    if (argc == 3 && std::wstring_view(argv[2]).starts_with(L"DomleafTest-")) {
        wchar_t current[128]{};
        DWORD bytes{};
        if (!GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), UOI_NAME,
                current, sizeof(current), &bytes) || std::wstring_view(current) != argv[2]) return 1;
        if (std::wstring_view(argv[1]) == L"binding") return close_during_binding();
        return std::wstring_view(argv[1]) == L"resize" ? resize_after_restore() : cancel_picker();
    }
    if (argc != 2) return 1;
    const std::wstring_view scenario(argv[1]);
    if (scenario != L"resize" && scenario != L"picker" && scenario != L"binding") return 1;
    auto name = L"DomleafTest-" + std::to_wstring(GetCurrentProcessId());
    HDESK desktop = CreateDesktopW(name.c_str(), nullptr, nullptr, 0, GENERIC_ALL, nullptr);
    if (!desktop) return 1;
    STARTUPINFOW startup{sizeof(startup)};
    startup.lpDesktop = name.data();
    PROCESS_INFORMATION process{};
    auto command = std::wstring(L"window_test ") + argv[1] + L" " + name;
    DWORD result = 1;
    if (CreateProcessW(argv[0], command.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW,
                       nullptr, nullptr, &startup, &process)) {
        if (WaitForSingleObject(process.hProcess, 30000) == WAIT_OBJECT_0) {
            GetExitCodeProcess(process.hProcess, &result);
        } else {
            TerminateProcess(process.hProcess, 1);
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    CloseDesktop(desktop);
    return result;
}
