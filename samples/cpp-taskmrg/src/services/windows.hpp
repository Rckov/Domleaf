#pragma once

#include <windows.h>

#include <cstdint>
#include <filesystem>
#include <memory>
#include <string>
#include <string_view>
#include <system_error>

namespace taskmgr {

std::string utf8(std::wstring_view text);
std::wstring wide(std::string_view text);
std::wstring folded(std::string_view text);
std::filesystem::path executable_directory();
std::string computer_name();
std::string windows_version();
void check(bool success, const char* operation);
void check_system(DWORD status, const char* operation);
std::int64_t file_time(FILETIME time) noexcept;

struct CloseHandleDeleter {
    void operator()(void* handle) const noexcept { CloseHandle(handle); }
};
using Handle = std::unique_ptr<void, CloseHandleDeleter>;

}