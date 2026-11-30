#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <shlobj.h>
#include <shellapi.h>

namespace {
HRESULT launch(const wchar_t* target) {
    SHELLEXECUTEINFOW info{sizeof(info)};
    info.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    info.lpVerb = L"open";
    info.lpFile = target;
    info.nShow = SW_SHOWNORMAL;
    return ShellExecuteExW(&info) ? S_OK : HRESULT_FROM_WIN32(GetLastError());
}
struct Pidl {
    PIDLIST_ABSOLUTE value{};
    ~Pidl() { CoTaskMemFree(value); }
};
}

extern "C" HRESULT domleaf_win_desktop(unsigned kind, const wchar_t* target, const wchar_t* parent, unsigned* result) {
    HRESULT hr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    if (FAILED(hr)) return hr;
    struct Apartment { ~Apartment() { CoUninitialize(); } } apartment;
    if (kind != 3) return launch(target);
    Pidl file;
    hr = SHParseDisplayName(target, nullptr, &file.value, 0, nullptr);
    if (SUCCEEDED(hr) && GetFileAttributesW(target) != INVALID_FILE_ATTRIBUTES) {
        hr = SHOpenFolderAndSelectItems(file.value, 0, nullptr, 0);
        if (SUCCEEDED(hr)) { *result = 1; return hr; }
    } else if (SUCCEEDED(hr)) {
        hr = HRESULT_FROM_WIN32(GetLastError());
    }
    if (!*parent) return hr;
    hr = launch(parent);
    if (SUCCEEDED(hr)) *result = 2;
    return hr;
}

extern "C" void domleaf_win_preferences(unsigned* theme, unsigned* motion) {
    DWORD light{}, size = sizeof(light);
    const auto status = RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr, &light, &size);
    *theme = 0;
    if (status == ERROR_SUCCESS) *theme = light ? 1 : 2;
    BOOL animation{};
    *motion = 0;
    if (SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &animation, 0)) {
        *motion = animation ? 1 : 2;
    }
}

namespace {
struct Notice { void (*wake)(void*); void* context; };
constexpr wchar_t settings_class[] = L"Domleaf.Settings.v8";
LRESULT CALLBACK settings_proc(HWND hwnd, UINT message, WPARAM w, LPARAM l) {
    if (message == WM_NCCREATE) {
        auto create = reinterpret_cast<const CREATESTRUCTW*>(l);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(create->lpCreateParams));
    }
    if (message == WM_SETTINGCHANGE || message == WM_THEMECHANGED || message == WM_SYSCOLORCHANGE) {
        auto* notice = reinterpret_cast<Notice*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        if (notice) notice->wake(notice->context);
    }
    return DefWindowProcW(hwnd, message, w, l);
}
}
extern "C" HWND domleaf_win_watch_preferences(Notice* notice) {
    WNDCLASSW wc{};
    wc.lpfnWndProc = settings_proc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = settings_class;
    if (!RegisterClassW(&wc)) return nullptr;
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, settings_class, L"", WS_POPUP,
        0, 0, 0, 0, nullptr, nullptr, wc.hInstance, notice);
    if (!hwnd) UnregisterClassW(settings_class, wc.hInstance);
    return hwnd;
}
extern "C" void domleaf_win_unwatch_preferences(HWND hwnd) {
    DestroyWindow(hwnd);
    UnregisterClassW(settings_class, GetModuleHandleW(nullptr));
}
