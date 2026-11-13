#include "administration.hpp"

#include <sddl.h>
#include <shellapi.h>
#include <shlobj.h>
#include <wtsapi32.h>

#include <chrono>
#include <thread>

namespace taskmgr {
namespace {

struct CloseService {
    void operator()(SC_HANDLE handle) const noexcept { CloseServiceHandle(handle); }
};
using ServiceHandle = std::unique_ptr<std::remove_pointer_t<SC_HANDLE>, CloseService>;

ServiceHandle manager(DWORD access) {
    ServiceHandle handle(OpenSCManagerW(nullptr, nullptr, access));
    check(static_cast<bool>(handle), "OpenSCManager");
    return handle;
}

struct WtsFree {
    void operator()(void* data) const noexcept { WTSFreeMemory(data); }
};

struct LocalFreeString {
    void operator()(wchar_t* data) const noexcept { LocalFree(data); }
};

std::string account(PSID sid, std::map<std::wstring, std::string>& accounts) {
    LPWSTR value = nullptr;
    check(ConvertSidToStringSidW(sid, &value) != 0, "ConvertSidToStringSid");
    const std::unique_ptr<wchar_t, LocalFreeString> sid_text(value);
    if (const auto found = accounts.find(value); found != accounts.end()) {
        return found->second;
    }
    DWORD user_size = 0, domain_size = 0;
    SID_NAME_USE type{};
    LookupAccountSidW(nullptr, sid, nullptr, &user_size, nullptr, &domain_size, &type);
    if (GetLastError() != ERROR_INSUFFICIENT_BUFFER) {
        return accounts.emplace(value, utf8(value)).first->second;
    }
    std::wstring user(user_size, L'\0'), domain(domain_size, L'\0');
    check(LookupAccountSidW(nullptr, sid, user.data(), &user_size, domain.data(), &domain_size, &type) != 0,
          "LookupAccountSid");
    user.resize(user_size);
    domain.resize(domain_size);
    return accounts.emplace(value, utf8(domain.empty() ? user : domain + L"\\" + user)).first->second;
}

std::wstring query_session(DWORD session, WTS_INFO_CLASS information) {
    LPWSTR result = nullptr;
    DWORD bytes = 0;
    check(WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, information, &result, &bytes) != 0,
          "WTSQuerySessionInformation");
    const std::unique_ptr<wchar_t, WtsFree> owned(result);
    return result;
}

void read_run_key(std::vector<StartupEntry>& result, HKEY root, REGSAM view, std::string_view scope) {
    HKEY key = nullptr;
    const auto status = RegOpenKeyExW(root, L"Software\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_QUERY_VALUE | view, &key);
    if (status == ERROR_FILE_NOT_FOUND || status == ERROR_ACCESS_DENIED) {
        return;
    }
    check_system(status, "Open Run registry key");
    const std::unique_ptr<std::remove_pointer_t<HKEY>, decltype(&RegCloseKey)> owned(key, RegCloseKey);
    DWORD max_name = 0, max_value = 0;
    check_system(RegQueryInfoKeyW(key, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr,
                                 &max_name, &max_value, nullptr, nullptr), "Read Run registry key");
    std::wstring name(static_cast<std::size_t>(max_name) + 1, L'\0');
    std::wstring value(static_cast<std::size_t>(max_value) / sizeof(wchar_t) + 1, L'\0');
    for (DWORD index = 0;; ++index) {
        DWORD name_size = static_cast<DWORD>(name.size());
        DWORD bytes = static_cast<DWORD>(value.size() * sizeof(wchar_t));
        DWORD type = 0;
        const auto next = RegEnumValueW(key, index, name.data(), &name_size, nullptr, &type,
                                       reinterpret_cast<BYTE*>(value.data()), &bytes);
        if (next == ERROR_NO_MORE_ITEMS) {
            return;
        }
        check_system(next, "Read Run registry entry");
        if (type == REG_SZ || type == REG_EXPAND_SZ) {
            std::wstring command(value.data(), bytes / sizeof(wchar_t));
            if (!command.empty() && command.back() == L'\0') {
                command.pop_back();
            }
            if (type == REG_EXPAND_SZ) {
                const DWORD length = ExpandEnvironmentStringsW(command.c_str(), nullptr, 0);
                check(length != 0, "Expand startup environment variables");
                std::wstring expanded(length, L'\0');
                const DWORD written = ExpandEnvironmentStringsW(command.c_str(), expanded.data(), length);
                check(written != 0 && written <= length, "Expand startup environment variables");
                expanded.resize(written - 1);
                command = std::move(expanded);
            }
            result.push_back({utf8({name.data(), name_size}), utf8(command), std::string(scope)});
        }
    }
}

void read_startup_folder(std::vector<StartupEntry>& result, const KNOWNFOLDERID& folder, std::string_view scope) {
    PWSTR path = nullptr;
    const auto status = SHGetKnownFolderPath(folder, 0, nullptr, &path);
    const std::unique_ptr<wchar_t, decltype(&CoTaskMemFree)> owned(path, CoTaskMemFree);
    if (status == HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)) {
        return;
    }
    if (FAILED(status)) {
        throw std::system_error(static_cast<int>(status), std::system_category(), "Read Startup folder path");
    }
    for (const auto& entry : std::filesystem::directory_iterator(path)) {
        if (entry.is_regular_file() && folded(utf8(entry.path().filename().native())) != L"DESKTOP.INI") {
            result.push_back({utf8(entry.path().stem().native()), utf8(entry.path().native()), std::string(scope)});
        }
    }
}

}

std::map<DWORD, Owner> read_owners(std::map<std::wstring, std::string>& accounts) {
    PWTS_PROCESS_INFOW entries = nullptr;
    DWORD count = 0;
    check(WTSEnumerateProcessesW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &entries, &count) != 0, "WTSEnumerateProcesses");
    const std::unique_ptr<WTS_PROCESS_INFOW, WtsFree> owned(entries);
    std::map<DWORD, Owner> owners;
    for (DWORD index = 0; index < count; ++index) {
        const auto& process = entries[index];
        if (process.pUserSid) {
            owners.emplace(process.ProcessId, Owner{process.SessionId, account(process.pUserSid, accounts)});
        }
    }
    return owners;
}

std::vector<Session> read_sessions() {
    PWTS_SESSION_INFOW entries = nullptr;
    DWORD count = 0;
    check(WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &entries, &count) != 0, "WTSEnumerateSessions");
    const std::unique_ptr<WTS_SESSION_INFOW, WtsFree> owned(entries);
    std::vector<Session> result;
    for (DWORD index = 0; index < count; ++index) {
        const auto& session = entries[index];
        auto user = query_session(session.SessionId, WTSUserName);
        if (!user.empty()) {
            auto domain = query_session(session.SessionId, WTSDomainName);
            result.push_back({session.SessionId, utf8(domain.empty() ? user : domain + L"\\" + user),
                              utf8(session.pWinStationName), session.State});
        }
    }
    return result;
}

std::vector<Service> read_services() {
    auto handle = manager(SC_MANAGER_ENUMERATE_SERVICE);
    std::vector<BYTE> buffer(64 * 1024);
    std::vector<Service> result;
    DWORD resume = 0;
    for (;;) {
        DWORD required = 0, count = 0;
        const BOOL complete = EnumServicesStatusExW(handle.get(), SC_ENUM_PROCESS_INFO, SERVICE_WIN32,
            SERVICE_STATE_ALL, buffer.data(), static_cast<DWORD>(buffer.size()), &required, &count, &resume, nullptr);
        if (!complete) {
            const auto error = GetLastError();
            if (error != ERROR_MORE_DATA) {
                check_system(error, "EnumServicesStatusEx");
            }
        }
        const auto* entries = reinterpret_cast<const ENUM_SERVICE_STATUS_PROCESSW*>(buffer.data());
        for (DWORD index = 0; index < count; ++index) {
            const auto& entry = entries[index];
            result.push_back({utf8(entry.lpServiceName), utf8(entry.lpDisplayName),
                              entry.ServiceStatusProcess.dwCurrentState, entry.ServiceStatusProcess.dwProcessId});
        }
        if (complete) {
            return result;
        }
        if (count == 0) {
            buffer.resize(required);
        }
    }
}

std::vector<StartupEntry> read_startup() {
    std::vector<StartupEntry> result;
    read_run_key(result, HKEY_CURRENT_USER, KEY_WOW64_64KEY, "CurrentUser");
    read_run_key(result, HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "AllUsers");
    read_run_key(result, HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "AllUsers32");
    read_startup_folder(result, FOLDERID_Startup, "CurrentUser");
    read_startup_folder(result, FOLDERID_CommonStartup, "AllUsers");
    return result;
}

void open_target(std::string_view target, bool elevated) {
    const auto file = wide(target);
    SHELLEXECUTEINFOW request{};
    request.cbSize = sizeof(request);
    request.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    request.lpVerb = elevated ? L"runas" : L"open";
    request.lpFile = file.c_str();
    request.nShow = SW_SHOWNORMAL;
    check(ShellExecuteExW(&request) != 0, "ShellExecuteEx");
}

void end_process(ProcessId id) {
    if (!id.created || id.pid == GetCurrentProcessId()) {
        check_system(ERROR_ACCESS_DENIED, "End process");
    }
    Handle process(OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, FALSE, id.pid));
    check(static_cast<bool>(process), "Open process");
    FILETIME created{}, exited{}, kernel{}, user{};
    check(GetProcessTimes(process.get(), &created, &exited, &kernel, &user) != 0, "GetProcessTimes");
    if (file_time(created) != *id.created) {
        check_system(ERROR_NOT_FOUND, "End process");
    }
    BOOL critical = FALSE;
    check(IsProcessCritical(process.get(), &critical) != 0, "IsProcessCritical");
    if (critical) {
        check_system(ERROR_ACCESS_DENIED, "End process");
    }
    check(TerminateProcess(process.get(), 1) != 0, "TerminateProcess");
}

void disconnect_session(DWORD session) {
    check(WTSDisconnectSession(WTS_CURRENT_SERVER_HANDLE, session, FALSE) != 0, "WTSDisconnectSession");
}

void logoff_session(DWORD session) {
    check(WTSLogoffSession(WTS_CURRENT_SERVER_HANDLE, session, FALSE) != 0, "WTSLogoffSession");
}

void change_service(std::string_view name, ServiceAction action) {
    auto scm = manager(SC_MANAGER_CONNECT);
    DWORD access = SERVICE_QUERY_STATUS;
    if (action != ServiceAction::start) {
        access |= SERVICE_STOP;
    }
    if (action != ServiceAction::stop) {
        access |= SERVICE_START;
    }
    const auto service_name = wide(name);
    ServiceHandle service(OpenServiceW(scm.get(), service_name.c_str(), access));
    check(static_cast<bool>(service), "OpenService");
    if (action != ServiceAction::start) {
        SERVICE_STATUS status{};
        check(ControlService(service.get(), SERVICE_CONTROL_STOP, &status) != 0, "Stop service");
    }
    if (action == ServiceAction::restart) {
        using namespace std::chrono_literals;
        const auto deadline = std::chrono::steady_clock::now() + 30s;
        for (;;) {
            SERVICE_STATUS_PROCESS status{};
            DWORD size = 0;
            check(QueryServiceStatusEx(service.get(), SC_STATUS_PROCESS_INFO, reinterpret_cast<BYTE*>(&status),
                                       sizeof(status), &size) != 0, "QueryServiceStatusEx");
            if (status.dwCurrentState == SERVICE_STOPPED) {
                break;
            }
            if (std::chrono::steady_clock::now() >= deadline) {
                check_system(ERROR_TIMEOUT, "Restart service");
            }
            std::this_thread::sleep_for(200ms);
        }
    }
    if (action != ServiceAction::stop) {
        check(StartServiceW(service.get(), 0, nullptr) != 0, "StartService");
    }
}

}