#include "windows.hpp"

#include <format>

namespace taskmgr {

std::string utf8(std::wstring_view text) {
    if (text.empty()) {
        return {};
    }
    const auto length = static_cast<int>(text.size());
    const int size = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, text.data(), length, nullptr, 0, nullptr, nullptr);
    check(size != 0, "WideCharToMultiByte");
    std::string output(size, '\0');
    check(WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, text.data(), length, output.data(), size, nullptr, nullptr) != 0,
          "WideCharToMultiByte");
    return output;
}

std::wstring wide(std::string_view text) {
    if (text.empty()) {
        return {};
    }
    const auto length = static_cast<int>(text.size());
    const int size = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, nullptr, 0);
    check(size != 0, "MultiByteToWideChar");
    std::wstring output(size, L'\0');
    check(MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, output.data(), size) != 0,
          "MultiByteToWideChar");
    return output;
}

std::wstring folded(std::string_view text) {
    auto value = wide(text);
    if (value.empty()) {
        return {};
    }
    const auto size = static_cast<int>(value.size());
    const int length = LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE, value.data(), size, nullptr, 0, nullptr, nullptr, 0);
    check(length != 0, "LCMapStringEx");
    std::wstring output(length, L'\0');
    check(LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE, value.data(), size, output.data(), length, nullptr, nullptr, 0) != 0,
          "LCMapStringEx");
    return output;
}

std::filesystem::path executable_directory() {
    std::wstring path(32768, L'\0');
    const DWORD length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
    check(length != 0 && length < path.size(), "GetModuleFileName");
    path.resize(length);
    return std::filesystem::path(path).parent_path();
}

std::string computer_name() {
    wchar_t name[MAX_COMPUTERNAME_LENGTH + 1]{};
    DWORD size = static_cast<DWORD>(std::size(name));
    check(GetComputerNameW(name, &size) != 0, "GetComputerName");
    return utf8({name, size});
}

std::string windows_version() {
    DWORD build = 0;
    wchar_t number[48]{};
    DWORD bytes = sizeof(number);
    auto key = L"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    check_system(RegGetValueW(HKEY_LOCAL_MACHINE, key, L"CurrentBuildNumber", RRF_RT_REG_SZ, nullptr, number, &bytes),
                 "Read Windows build number");
    bytes = sizeof(build);
    const auto status = RegGetValueW(HKEY_LOCAL_MACHINE, key, L"UBR", RRF_RT_REG_DWORD, nullptr, &build, &bytes);
    if (status == ERROR_FILE_NOT_FOUND) {
        return "Microsoft Windows 10.0." + utf8(number);
    }
    check_system(status, "Read Windows revision");
    return std::format("Microsoft Windows 10.0.{}.{}", utf8(number), build);
}

void check(bool success, const char* operation) {
    if (!success) {
        check_system(GetLastError(), operation);
    }
}

void check_system(DWORD status, const char* operation) {
    if (status != ERROR_SUCCESS) {
        throw std::system_error(static_cast<int>(status), std::system_category(), operation);
    }
}

std::int64_t file_time(FILETIME time) noexcept {
    return (static_cast<std::int64_t>(time.dwHighDateTime) << 32) | time.dwLowDateTime;
}

}