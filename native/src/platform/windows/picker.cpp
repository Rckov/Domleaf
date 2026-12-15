#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <shobjidl.h>
#include <shlobj.h>
#include <wrl/client.h>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

using Microsoft::WRL::ComPtr;

namespace {
constexpr UINT cancel_picker = WM_APP + 27;
constexpr HRESULT canceled = HRESULT_FROM_WIN32(ERROR_CANCELLED);
struct Filter { const wchar_t* name; const wchar_t* pattern; };
struct Input {
    std::uintptr_t owner;
    std::uint32_t kind, multiple, overwrite;
    const wchar_t *title, *folder, *filename, *extension;
    const Filter* filters;
    size_t count;
};
using Ready = int (*)(void*, std::uintptr_t);
using Item = void (*)(void*, const wchar_t*, size_t);
struct Worker {
    IFileDialog* dialog;
    Ready ready;
    void* context;
    HWND messages{};
    ~Worker() {
        ready(context, 0);
        if (messages) DestroyWindow(messages);
    }
};

enum class AlertControls { none, ok, other };

BOOL CALLBACK inspect_alert_control(HWND child, LPARAM data) noexcept {
    auto& controls = *reinterpret_cast<AlertControls*>(data);
    wchar_t kind[32]{};
    GetClassNameW(child, kind, 32);
    const std::wstring_view name(kind);
    if (name == L"Button") {
        // DirectUI hosts the default button with control ID zero, even for an OK-only alert.
        const int id = GetDlgCtrlID(child);
        if (controls == AlertControls::none && (id == IDOK || id == 0) &&
            IsWindowVisible(child) && IsWindowEnabled(child) &&
            (GetWindowLongPtrW(child, GWL_STYLE) & BS_TYPEMASK) == BS_DEFPUSHBUTTON) {
            controls = AlertControls::ok;
            return TRUE;
        }
    } else if (!name.empty() && (!IsWindowVisible(child) || name == L"Static" ||
               name == L"DirectUIHWND" || name == L"CtrlNotifySink")) {
        return TRUE;
    }
    controls = AlertControls::other;
    return FALSE;
}

void dismiss_picker_alert(HWND picker) noexcept {
    HWND popup = GetWindow(picker, GW_ENABLEDPOPUP);
    if (!popup || GetWindow(popup, GW_OWNER) != picker ||
        GetWindowThreadProcessId(popup, nullptr) != GetCurrentThreadId() ||
        !IsWindowVisible(popup) || !IsWindowEnabled(popup)) return;
    wchar_t kind[32]{};
    GetClassNameW(popup, kind, 32);
    if (std::wstring_view(kind) != L"#32770" ||
        SendMessageW(popup, DM_GETDEFID, 0, 0) != MAKELRESULT(IDOK, DC_HASDEFID)) return;

    // Overwrite confirmation can also report IDOK. Leave every choice to the user.
    AlertControls controls{};
    EnumChildWindows(popup, inspect_alert_control, reinterpret_cast<LPARAM>(&controls));
    if (controls == AlertControls::ok) PostMessageW(popup, WM_CLOSE, 0, 0);
}

LRESULT CALLBACK procedure(HWND hwnd, UINT message, WPARAM w, LPARAM l) noexcept {
    if (message == WM_NCCREATE) {
        const auto* create = reinterpret_cast<const CREATESTRUCTW*>(l);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(create->lpCreateParams));
    }
    if (message == cancel_picker || (message == WM_TIMER && w == cancel_picker)) {
        auto* worker = reinterpret_cast<Worker*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        if (!worker) return 0;
        // IFileDialog::Close can report success while Show is still running.
        // Wait for the picker itself, including while a confirmation disables it.
        ComPtr<IOleWindow> window;
        HWND picker{};
        if (SUCCEEDED(worker->dialog->QueryInterface(IID_PPV_ARGS(&window)))) {
            if (SUCCEEDED(window->GetWindow(&picker)) && picker && IsWindowVisible(picker) &&
                GetWindowThreadProcessId(picker, nullptr) == GetCurrentThreadId()) {
                if (!IsWindowEnabled(picker)) {
                    dismiss_picker_alert(picker);
                } else if (PostMessageW(picker, WM_CLOSE, 0, 0)) {
                    KillTimer(hwnd, cancel_picker);
                    return 0;
                }
            }
            if (message == WM_TIMER || SetTimer(hwnd, cancel_picker, 50, nullptr)) return 0;
        }
        worker->dialog->Close(canceled);
        return 0;
    }
    return DefWindowProcW(hwnd, message, w, l);
}
struct Apartment { ~Apartment() { CoUninitialize(); } };

HRESULT selected(IShellItem* item, Item receive, void* context) {
    PWSTR path{};
    const HRESULT hr = item->GetDisplayName(SIGDN_FILESYSPATH, &path);
    if (FAILED(hr)) return hr;
    receive(context, path, wcslen(path));
    CoTaskMemFree(path);
    return S_OK;
}

HRESULT show(const Input& in, Ready ready, Item receive, void* context) {
    HRESULT hr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    if (FAILED(hr)) return hr;
    Apartment apartment;
    ComPtr<IFileDialog> dialog;
    hr = CoCreateInstance(in.kind == 3 ? CLSID_FileSaveDialog : CLSID_FileOpenDialog,
        nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&dialog));
    if (FAILED(hr)) return hr;
    FILEOPENDIALOGOPTIONS flags{};
    if (FAILED(hr = dialog->GetOptions(&flags))) return hr;
    flags |= FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
    if (in.kind == 2) flags |= FOS_PICKFOLDERS;
    if (in.multiple) flags |= FOS_ALLOWMULTISELECT;
    if (in.kind == 3) {
        if (in.overwrite) flags |= FOS_OVERWRITEPROMPT;
        else flags &= ~FOS_OVERWRITEPROMPT;
    }
    if (FAILED(hr = dialog->SetOptions(flags))) return hr;
    if (*in.title && FAILED(hr = dialog->SetTitle(in.title))) return hr;
    if (*in.filename && FAILED(hr = dialog->SetFileName(in.filename))) return hr;
    if (*in.extension && FAILED(hr = dialog->SetDefaultExtension(in.extension))) return hr;
    if (*in.folder) {
        ComPtr<IShellItem> folder;
        if (SUCCEEDED(SHCreateItemFromParsingName(in.folder, nullptr, IID_PPV_ARGS(&folder))))
            dialog->SetDefaultFolder(folder.Get());
    }
    std::vector<COMDLG_FILTERSPEC> filters;
    for (size_t i = 0; i < in.count; ++i) filters.push_back({in.filters[i].name, in.filters[i].pattern});
    if (!filters.empty() && FAILED(hr = dialog->SetFileTypes(static_cast<UINT>(filters.size()), filters.data()))) return hr;
    const auto class_name = L"Domleaf.FilePicker.Cancel.v8." + std::to_wstring(GetCurrentThreadId());
    WNDCLASSW wc{};
    wc.lpfnWndProc = procedure;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = class_name.c_str();
    if (!RegisterClassW(&wc)) return HRESULT_FROM_WIN32(GetLastError());
    struct Registration {
        const WNDCLASSW& wc;
        ~Registration() { UnregisterClassW(wc.lpszClassName, wc.hInstance); }
    } registration{wc};
    Worker worker{dialog.Get(), ready, context};
    worker.messages = CreateWindowExW(0, class_name.c_str(), L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, wc.hInstance, &worker);
    if (!worker.messages) return HRESULT_FROM_WIN32(GetLastError());
    if (!ready(context, reinterpret_cast<std::uintptr_t>(worker.messages))) return canceled;
    if (FAILED(hr = dialog->Show(reinterpret_cast<HWND>(in.owner)))) return hr;
    if (in.kind == 3) {
        ComPtr<IShellItem> item;
        if (FAILED(hr = dialog->GetResult(&item))) return hr;
        return selected(item.Get(), receive, context);
    }
    ComPtr<IFileOpenDialog> open;
    ComPtr<IShellItemArray> items;
    DWORD count{};
    if (FAILED(hr = dialog.As(&open)) || FAILED(hr = open->GetResults(&items)) || FAILED(hr = items->GetCount(&count))) return hr;
    for (DWORD i = 0; i < count; ++i) {
        ComPtr<IShellItem> item;
        if (FAILED(hr = items->GetItemAt(i, &item)) || FAILED(hr = selected(item.Get(), receive, context))) return hr;
    }
    return S_OK;
}
}

extern "C" HRESULT domleaf_win_picker(const Input* input, Ready ready, Item item, void* context) noexcept {
    try { return show(*input, ready, item, context); }
    catch (const std::bad_alloc&) { return E_OUTOFMEMORY; }
    catch (...) { return E_FAIL; }
}
extern "C" void domleaf_win_cancel_picker(std::uintptr_t messages) noexcept {
    PostMessageW(reinterpret_cast<HWND>(messages), cancel_picker, 0, 0);
}
extern "C" int domleaf_win_mime_extension(const wchar_t* mime, wchar_t* buffer, DWORD capacity) noexcept {
    try {
        const std::wstring key = std::wstring(L"MIME\\Database\\Content Type\\") + mime;
        DWORD length = capacity * sizeof(wchar_t);
        return RegGetValueW(HKEY_CLASSES_ROOT, key.c_str(), L"Extension", RRF_RT_REG_SZ,
            nullptr, buffer, &length) == ERROR_SUCCESS;
    } catch (...) { return 0; }
}
