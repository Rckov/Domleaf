#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <domleaf/application.hpp>
#include <chrono>
#include <filesystem>
#include <fstream>
#include <format>
#include <future>
#include <iostream>
#include <thread>

using namespace domleaf;
using namespace std::chrono_literals;

static BOOL CALLBACK filename_edit(HWND child, LPARAM out) {
    wchar_t type[32]{};
    GetClassNameW(child, type, 32);
    const auto id = GetDlgCtrlID(child);
    if ((id != 1148 && id != 1152 && id != 1001) || std::wstring_view(type) != L"Edit") return TRUE;
    *reinterpret_cast<HWND*>(out) = child;
    return FALSE;
}

static bool select_file(const std::wstring& title, const std::filesystem::path& path) {
    for (int i = 0; i < 200; ++i) {
        std::this_thread::sleep_for(50ms);
        HWND panel = FindWindowW(L"#32770", title.c_str()), edit{};
        DWORD process{};
        if (!panel || !GetWindowThreadProcessId(panel, &process) || process != GetCurrentProcessId()) continue;
        EnumChildWindows(panel, filename_edit, reinterpret_cast<LPARAM>(&edit));
        auto ok = GetDlgItem(panel, IDOK);
        if (!edit || !ok) continue;
        std::this_thread::sleep_for(400ms);
        if (!SetWindowTextW(edit, path.c_str())) return false;
        std::this_thread::sleep_for(200ms);
        return PostMessageW(ok, BM_CLICK, 0, 0) != FALSE;
    }
    return false;
}

static std::wstring object_name(HANDLE object) {
    wchar_t name[256]{};
    DWORD needed{};
    if (!GetUserObjectInformationW(object, UOI_NAME, name, sizeof(name), &needed)) return {};
    return name;
}

static int private_clipboard(const std::wstring& station) {
    if (station.size() != 40 || !station.starts_with(L"Domleaf-") ||
        station.find_first_not_of(L"0123456789abcdef", 8) != std::wstring::npos ||
        object_name(GetProcessWindowStation()) != station ||
        object_name(GetThreadDesktop(GetCurrentThreadId())) != L"Probe") return 2;
    Application app([](auto) -> std::optional<std::string> { return "<html><body>Clipboard</body></html>"; });
    auto window = app.open_window({.page = "memory:/clipboard.html"});
    const std::vector<std::optional<std::string>> samples{std::nullopt, "", "Unicode \xCE\xA9"};
    size_t index = 0;
    std::function<void()> read = [&] {
        window.clipboard().get_text([&](Result<std::optional<std::string>> result) {
            auto value = std::get_if<std::optional<std::string>>(&result);
            if (!value || *value != samples[index]) { app.quit(); return; }
            if (++index == samples.size()) { app.quit(); return; }
            window.clipboard().set_text(*samples[index], [&](Result<void> written) {
                if (std::holds_alternative<std::monostate>(written)) read();
                else app.quit();
            });
        });
    };
    window.wait_for_open([&](Result<void> opened) {
        if (std::holds_alternative<std::monostate>(opened)) read();
        else app.quit();
    });
    app.run();
    return index == samples.size() ? 0 : 1;
}

static int run_clipboard_worker(const std::filesystem::path& executable) {
    const auto name = std::format(L"Domleaf-{:016x}{:016x}", GetCurrentProcessId(), GetTickCount64());
    const auto original = GetProcessWindowStation();
    const auto station = CreateWindowStationW(name.c_str(), CWF_CREATE_ONLY, MAXIMUM_ALLOWED, nullptr);
    if (!station) {
        std::cerr << "CreateWindowStationW failed: " << GetLastError() << '\n';
        return 1;
    }
    HDESK desktop{};
    if (SetProcessWindowStation(station)) {
        desktop = CreateDesktopW(L"Probe", nullptr, nullptr, 0, MAXIMUM_ALLOWED, nullptr);
        if (!SetProcessWindowStation(original)) return 1;
    }
    if (!desktop) {
        CloseWindowStation(station);
        return 1;
    }
    auto desktop_name = name + L"\\Probe";
    auto command = L"\"" + executable.wstring() + L"\" clipboard-private-child " + name;
    STARTUPINFOW startup{};
    startup.cb = sizeof(startup);
    startup.lpDesktop = desktop_name.data();
    PROCESS_INFORMATION child{};
    DWORD code = 1;
    if (CreateProcessW(executable.c_str(), command.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &startup, &child)) {
        CloseHandle(child.hThread);
        if (WaitForSingleObject(child.hProcess, 45000) == WAIT_OBJECT_0) {
            if (!GetExitCodeProcess(child.hProcess, &code)) code = 1;
        } else if (TerminateProcess(child.hProcess, 1)) {
            WaitForSingleObject(child.hProcess, INFINITE);
        }
        CloseHandle(child.hProcess);
    }
    if (!CloseDesktop(desktop)) code = 1;
    if (!CloseWindowStation(station)) code = 1;
    return code == 0 ? 0 : 1;
}

int wmain(int argc, wchar_t** argv) {
    if (argc == 2 && std::wstring_view(argv[1]) == L"clipboard-private")
        return run_clipboard_worker(std::filesystem::absolute(argv[0]));
    if (argc == 3 && std::wstring_view(argv[1]) == L"clipboard-private-child") return private_clipboard(argv[2]);
    if (argc != 2) return 2;
    try {
        const auto fixture = std::filesystem::absolute(argv[1]);
        std::ifstream source(fixture, std::ios::binary);
        if (!source) return 2;
        std::vector<std::uint8_t> expected{std::istreambuf_iterator<char>(source), {}};
        const std::string title = "Domleaf C++ storage " + std::to_string(GetCurrentProcessId());
        const auto root = std::filesystem::temp_directory_path() / ("Domleaf-cpp-" + std::to_string(GetCurrentProcessId()) + "-" +
            std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
        if (!std::filesystem::create_directory(root)) return 2;
        const auto copy = root / L"Копия с пробелом.txt";
        struct Cleanup {
            std::filesystem::path root, copy;
            ~Cleanup() { std::error_code ignored; std::filesystem::remove(copy, ignored); std::filesystem::remove(root, ignored); }
        } cleanup{root, copy};
        std::optional<Stream> stream;
        {
            Application app([](auto) -> std::optional<std::string> { return "<html><body>Storage</body></html>"; });
            auto window = app.open_window({.page = "memory:/storage.html"});
            bool capabilities = false;
            const auto preferences = app.preferences().current();
            std::jthread automation([&] {
                if (!select_file(std::wstring(title.begin(), title.end()), fixture)) {
                    app.dispatcher().post([&] { app.quit(); });
                    return;
                }
                std::wstring modal(title.begin(), title.end());
                modal += L" message";
                for (int i = 0; i < 200; ++i) {
                    auto hwnd = FindWindowW(nullptr, modal.c_str());
                    DWORD pid{};
                    if (hwnd && GetWindowThreadProcessId(hwnd, &pid) && pid == GetCurrentProcessId()) {
                        PostMessageW(hwnd, WM_KEYDOWN, VK_RETURN, 1);
                        const std::wstring prefix(title.begin(), title.end());
                        if (!select_file(prefix + L" folder", root) || !select_file(prefix + L" save", copy))
                            app.dispatcher().post([&] { app.quit(); });
                        return;
                    }
                    std::this_thread::sleep_for(50ms);
                }
                app.dispatcher().post([&] { app.quit(); });
            });
            window.wait_for_open([&](Result<void> opened) {
                if (!std::holds_alternative<std::monostate>(opened)) throw std::runtime_error("Window failed to open");
                app.get_capabilities([&](Result<PlatformCapabilities> result) {
                    const auto& caps = std::get<PlatformCapabilities>(result);
                    capabilities = caps.is_available(PlatformCapability::open_file) && caps.is_available(PlatformCapability::reveal_item)
                        && caps.is_available(PlatformCapability::theme) == (preferences.theme != PlatformTheme::unspecified);
                });
                window.dialogs().open_files({.title = title}, [&](Result<std::vector<StorageFile>> result) {
                    auto file = std::get<std::vector<StorageFile>>(result).at(0);
                    const auto path = file.local_path();
                    if (!path || file.uri().empty() || !std::filesystem::equivalent(std::filesystem::u8path(*path), fixture))
                        throw std::runtime_error("Picker returned a different fixture or no URI");
                    app.desktop().reveal(file, [&, file](Result<RevealResult> reveal) {
                        if (std::get<RevealResult>(reveal) != RevealResult::selection_requested) throw std::runtime_error("Reveal failed");
                        window.dialogs().show_message({.title = title + " message", .text = "Confirm", .buttons = MessageButtons::ok},
                            [&, file](Result<MessageResult> answer) {
                                if (std::get<MessageResult>(answer) != MessageResult::ok) throw std::runtime_error("Message result");
                                file.open_read([&](Result<Stream> openedStream) {
                                    stream.emplace(std::get<Stream>(std::move(openedStream)));
                                    window.dialogs().open_folders({.title = title + " folder"}, [&](Result<std::vector<StorageFolder>> picked) {
                                        auto folder = std::get<std::vector<StorageFolder>>(picked).at(0);
                                        window.dialogs().save_file({.title = title + " save", .suggested_start_folder = folder,
                                            .suggested_file_name = "copy.txt"}, [&](Result<std::optional<StorageFile>> saved) {
                                            auto output = std::get<std::optional<StorageFile>>(saved).value();
                                            const auto target = output.local_path();
                                            if (!target || std::filesystem::u8path(*target).lexically_normal() != copy.lexically_normal())
                                                throw std::runtime_error("Refusing to write outside the test fixture");
                                            if (std::filesystem::exists(copy)) throw std::runtime_error("Save created file");
                                            output.open_write(StorageWriteMode::create_new, [&](Result<Stream> result) {
                                                auto writer = std::get<Stream>(std::move(result));
                                                writer.write(expected);
                                                writer.flush();
                                                writer.close();
                                                writer.close();
                                                try { writer.flush(); throw std::runtime_error("Closed stream accepted flush"); }
                                                catch (const Error& e) { if (e.code() != ErrorCode::disposed) throw; }
                                                app.quit();
                                            });
                                        });
                                    });
                                });
                            });
                    });
                });
            });
            app.run();
            if (!capabilities) return 1;
        }
        if (!stream) return 1;
        std::ifstream copied(copy, std::ios::binary);
        if (!copied || std::vector<std::uint8_t>(std::istreambuf_iterator<char>(copied), {}) != expected) return 1;
        std::promise<Result<std::vector<std::uint8_t>>> done;
        auto ready = done.get_future();
        auto read = stream->read_async(expected.size(), [&](auto result) { done.set_value(std::move(result)); });
        if (!read.id() || ready.wait_for(10s) != std::future_status::ready ||
            std::get<std::vector<std::uint8_t>>(ready.get()) != expected) return 1;
        std::uint8_t eof{};
        if (stream->read({&eof, 1}) != 0) return 1;
        stream->close();
        read.cancel();
        std::cout << "PASS C++ COM picker and stream I/O after application destruction\n";
        return 0;
    } catch (const std::exception& error) { std::cerr << error.what() << '\n'; return 1; }
}
