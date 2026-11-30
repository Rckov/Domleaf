#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <cwchar>
#include <cstring>

namespace {
struct Memory {
    HGLOBAL handle{};
    ~Memory() { if (handle) GlobalFree(handle); }
};
DWORD failure() {
    const DWORD code = GetLastError();
    return code ? code : ERROR_GEN_FAILURE;
}
DWORD write_text(const wchar_t* text, size_t count) {
    Memory memory{GlobalAlloc(GMEM_MOVEABLE, (count + 1) * sizeof(wchar_t))};
    if (!memory.handle) return failure();
    void* data = GlobalLock(memory.handle);
    if (!data) return failure();
    std::memcpy(data, text, (count + 1) * sizeof(wchar_t));
    SetLastError(ERROR_SUCCESS);
    if (!GlobalUnlock(memory.handle) && GetLastError()) return failure();
    if (!EmptyClipboard() || !SetClipboardData(CF_UNICODETEXT, memory.handle)) return failure();
    memory.handle = nullptr;
    return ERROR_SUCCESS;
}
using Receive = void (*)(void*, const wchar_t*, size_t);
DWORD read_text(Receive receive, void* context) {
    if (!IsClipboardFormatAvailable(CF_UNICODETEXT)) return ERROR_SUCCESS;
    HANDLE memory = GetClipboardData(CF_UNICODETEXT);
    if (!memory) return failure();
    const size_t capacity = GlobalSize(memory) / sizeof(wchar_t);
    if (!capacity) return ERROR_INVALID_DATA;
    const auto* data = static_cast<const wchar_t*>(GlobalLock(memory));
    if (!data) return failure();
    const auto* end = std::wmemchr(data, L'\0', capacity);
    if (end) receive(context, data, end - data);
    SetLastError(ERROR_SUCCESS);
    if (!GlobalUnlock(memory) && GetLastError()) return failure();
    return end ? ERROR_SUCCESS : ERROR_INVALID_DATA;
}
}

extern "C" DWORD domleaf_win_clipboard(HWND owner, const wchar_t* text, size_t count, Receive receive, void* context) {
    if (!OpenClipboard(owner)) return failure();
    const auto status = text ? write_text(text, count) : read_text(receive, context);
    if (!CloseClipboard()) return failure();
    return status;
}

extern "C" bool domleaf_win_clipboard_available() {
    wchar_t name[256]{};
    DWORD needed{};
    if (!GetUserObjectInformationW(GetProcessWindowStation(), UOI_NAME, name, sizeof(name), &needed)) return false;
    HWINSTA station = OpenWindowStationW(name, FALSE, WINSTA_ACCESSCLIPBOARD);
    if (!station) return false;
    CloseWindowStation(station);
    return true;
}
