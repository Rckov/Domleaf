#include "administration.hpp"

#include <winsock2.h>
#include <ws2ipdef.h>
#include <iphlpapi.h>
#include <pdh.h>
#include <pdhmsg.h>
#include <psapi.h>
#include <tlhelp32.h>

#include <algorithm>

namespace taskmgr {
namespace {

using Counters = std::map<std::wstring, double>;

class PerformanceCounters {
public:
    PerformanceCounters() {
        check_system(PdhOpenQueryW(nullptr, 0, &query_), "PdhOpenQuery");
    }
    ~PerformanceCounters() { PdhCloseQuery(query_); }
    PerformanceCounters(const PerformanceCounters&) = delete;
    PerformanceCounters& operator=(const PerformanceCounters&) = delete;

    PDH_HCOUNTER add(const wchar_t* path) {
        PDH_HCOUNTER counter = nullptr;
        if (PdhAddEnglishCounterW(query_, path, 0, &counter) != ERROR_SUCCESS) {
            return nullptr;
        }
        return counter;
    }

    void collect() {
        const auto status = PdhCollectQueryData(query_);
        if (status != PDH_NO_DATA) {
            check_system(status, "PdhCollectQueryData");
        }
    }

    Counters read(PDH_HCOUNTER counter) const {
        if (!counter) {
            return {};
        }
        DWORD bytes = 0, count = 0;
        const auto status = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &bytes, &count, nullptr);
        if (empty(status) || (status == ERROR_SUCCESS && count == 0)) {
            return {};
        }
        if (status != PDH_MORE_DATA) {
            check_system(status, "Measure PDH counter data");
        }
        std::vector<BYTE> buffer(bytes);
        const auto values = reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(buffer.data());
        const auto result = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &bytes, &count, values);
        if (empty(result) || result == PDH_MORE_DATA) {
            return {};
        }
        check_system(result, "Read PDH counter data");
        Counters counters;
        for (DWORD index = 0; index < count; ++index) {
            const auto& [name, value] = values[index];
            if (value.CStatus <= PDH_CSTATUS_NEW_DATA) {
                counters.insert_or_assign(name, value.doubleValue);
            }
        }
        return counters;
    }

private:
    static bool empty(PDH_STATUS status) {
        return status == PDH_NO_DATA || status == PDH_CALC_NEGATIVE_DENOMINATOR;
    }
    PDH_HQUERY query_{};
};

std::optional<double> total(const Counters& counters) {
    const auto entry = counters.find(L"_Total");
    return entry == counters.end() ? std::nullopt : std::optional(entry->second);
}

std::string processor_name() {
    wchar_t output[256]{};
    DWORD bytes = sizeof(output);
    check_system(RegGetValueW(HKEY_LOCAL_MACHINE, L"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
                              L"ProcessorNameString", RRF_RT_REG_SZ, nullptr, output, &bytes), "Read processor name");
    std::wstring name(output);
    const auto first = name.find_first_not_of(L" \t");
    return first == std::wstring::npos ? std::string{} : utf8(name.substr(first, name.find_last_not_of(L" \t") - first + 1));
}

Memory read_memory() {
    MEMORYSTATUSEX memory{};
    memory.dwLength = sizeof(memory);
    check(GlobalMemoryStatusEx(&memory) != 0, "GlobalMemoryStatusEx");
    PERFORMANCE_INFORMATION perf{};
    check(GetPerformanceInfo(&perf, sizeof(perf)) != 0, "GetPerformanceInfo");
    const auto bytes = [&](SIZE_T pages) { return static_cast<std::int64_t>(pages * perf.PageSize); };
    return {static_cast<std::int64_t>(memory.ullTotalPhys), static_cast<std::int64_t>(memory.ullAvailPhys),
            bytes(perf.SystemCache), bytes(perf.CommitTotal), bytes(perf.CommitLimit), bytes(perf.KernelPaged),
            bytes(perf.KernelNonpaged), perf.HandleCount, perf.ThreadCount};
}

std::vector<Volume> read_volumes() {
    const DWORD drives = GetLogicalDrives();
    check(drives != 0, "GetLogicalDrives");
    std::vector<Volume> volumes;
    for (unsigned index = 0; index < 26; ++index) {
        if (!(drives & (1u << index))) {
            continue;
        }
        wchar_t root[]{static_cast<wchar_t>(L'A' + index), L':', L'\\', L'\0'};
        const auto type = GetDriveTypeW(root);
        ULARGE_INTEGER available{}, size{};
        if ((type == DRIVE_FIXED || type == DRIVE_REMOVABLE) &&
            GetDiskFreeSpaceExW(root, &available, &size, nullptr) && size.QuadPart > 0) {
            volumes.push_back({utf8(root), (1 - static_cast<double>(available.QuadPart) / size.QuadPart) * 100});
        }
    }
    return volumes;
}

using Traffic = std::pair<std::uint64_t, std::uint64_t>;

std::vector<Network> read_networks(double seconds, std::map<std::uint64_t, Traffic>& previous) {
    PMIB_IF_TABLE2 table = nullptr;
    check_system(GetIfTable2(&table), "GetIfTable2");
    const std::unique_ptr<MIB_IF_TABLE2, decltype(&FreeMibTable)> owned(table, FreeMibTable);
    std::map<std::uint64_t, Traffic> current;
    std::vector<Network> result;
    for (ULONG index = 0; index < table->NumEntries; ++index) {
        const auto& row = table->Table[index];
        if (row.OperStatus != IfOperStatusUp || row.Type == IF_TYPE_SOFTWARE_LOOPBACK) {
            continue;
        }
        const auto id = row.InterfaceLuid.Value;
        Network reading{};
        const auto before = previous.find(id);
        if (seconds > 0 && before != previous.end()) {
            if (row.InOctets >= before->second.first) {
                reading.download = static_cast<double>(row.InOctets - before->second.first) / seconds;
            }
            if (row.OutOctets >= before->second.second) {
                reading.upload = static_cast<double>(row.OutOctets - before->second.second) / seconds;
            }
        }
        current.emplace(id, Traffic{row.InOctets, row.OutOctets});
        result.push_back(reading);
    }
    previous = std::move(current);
    return result;
}

std::map<DWORD, HWND> process_windows() {
    struct Windows {
        std::map<DWORD, HWND> handles;
        std::exception_ptr error;

        static BOOL CALLBACK add(HWND window, LPARAM context) noexcept {
            if (!IsWindowVisible(window) || GetWindow(window, GW_OWNER)) {
                return TRUE;
            }
            auto& windows = *reinterpret_cast<Windows*>(context);
            DWORD pid = 0;
            GetWindowThreadProcessId(window, &pid);
            try {
                windows.handles.try_emplace(pid, window);
                return TRUE;
            } catch (...) {
                windows.error = std::current_exception();
                return FALSE;
            }
        }
    } windows;
    const BOOL success = EnumWindows(Windows::add, reinterpret_cast<LPARAM>(&windows));
    if (windows.error) {
        std::rethrow_exception(windows.error);
    }
    check(success != 0, "EnumWindows");
    return std::move(windows.handles);
}

struct ProcessCounters {
    std::int64_t cpu_ticks;
    std::optional<std::int64_t> read, written;
    std::optional<std::string> path;
};

class ProcessSampler {
public:
    std::vector<Process> read(double seconds) {
        std::map<DWORD, Owner> owners;
        try {
            owners = read_owners(accounts_);
        } catch (const std::system_error& error) {
            if (error.code().value() != ERROR_ACCESS_DENIED) {
                throw;
            }
        }
        auto windows = process_windows();
        const HANDLE handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        check(handle != INVALID_HANDLE_VALUE, "CreateToolhelp32Snapshot");
        Handle snapshot(handle);
        PROCESSENTRY32W entry{};
        entry.dwSize = sizeof(entry);
        check(Process32FirstW(snapshot.get(), &entry) != 0, "Process32First");
        std::map<ProcessId, ProcessCounters> current;
        std::vector<Process> result;
        const DWORD processors = GetActiveProcessorCount(ALL_PROCESSOR_GROUPS);
        do {
            if (entry.th32ProcessID == 0) {
                continue;
            }
            const auto pid = entry.th32ProcessID;
            std::wstring_view name(entry.szExeFile);
            if (name.size() >= 4 && CompareStringOrdinal(name.data() + name.size() - 4, 4, L".exe", 4, TRUE) == CSTR_EQUAL) {
                name.remove_suffix(4);
            }
            Process process{};
            process.id.pid = pid;
            process.name = utf8(name);
            if (auto owner = owners.find(pid); owner != owners.end()) {
                process.owner = owner->second;
            }
            Handle opened(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid));
            FILETIME created{}, exited{}, kernel{}, user{};
            if (opened && GetProcessTimes(opened.get(), &created, &exited, &kernel, &user)) {
                process.id.created = file_time(created);
                process.cpu_ticks = file_time(kernel) + file_time(user);
                process.threads = entry.cntThreads;
                PROCESS_MEMORY_COUNTERS memory{};
                if (GetProcessMemoryInfo(opened.get(), &memory, sizeof(memory))) {
                    process.memory = static_cast<std::int64_t>(memory.WorkingSetSize);
                }
                IO_COUNTERS io{};
                if (GetProcessIoCounters(opened.get(), &io)) {
                    process.read = static_cast<std::int64_t>(io.ReadTransferCount);
                    process.written = static_cast<std::int64_t>(io.WriteTransferCount);
                }
                const auto before = previous_.find(process.id);
                if (before != previous_.end()) {
                    process.path = before->second.path;
                    if (seconds > 0 && processors != 0) {
                        process.cpu = std::clamp(static_cast<double>(*process.cpu_ticks - before->second.cpu_ticks) /
                                                 (seconds * 100000 * processors), 0.0, 100.0);
                        if (process.read && process.written && before->second.read && before->second.written) {
                            process.io_rate = static_cast<double>(*process.read - *before->second.read +
                                                                  *process.written - *before->second.written) / seconds;
                        }
                    }
                } else {
                    DWORD length = static_cast<DWORD>(std::size(path_));
                    if (QueryFullProcessImageNameW(opened.get(), 0, path_, &length)) {
                        process.path = utf8({path_, length});
                    }
                }
                if (auto window = windows.find(pid); window != windows.end()) {
                    process.hung = IsHungAppWindow(window->second) != 0;
                }
                current.emplace(process.id, ProcessCounters{*process.cpu_ticks, process.read, process.written, process.path});
            }
            result.push_back(std::move(process));
        } while (Process32NextW(snapshot.get(), &entry));
        const auto status = GetLastError();
        if (status != ERROR_NO_MORE_FILES) {
            check_system(status, "Process32Next");
        }
        previous_ = std::move(current);
        return result;
    }

private:
    wchar_t path_[32768]{};
    std::map<std::wstring, std::string> accounts_;
    std::map<ProcessId, ProcessCounters> previous_;
};

template<class Read>
auto read_if_permitted(Read read) -> decltype(read()) {
    try {
        return read();
    } catch (const std::system_error& error) {
        if (error.code().value() == ERROR_ACCESS_DENIED) {
            return {};
        }
        throw;
    }
}

}

struct SystemSampler::State {
    PerformanceCounters counters;
    PDH_HCOUNTER cores = counters.add(LR"(\Processor Information(*)\% Processor Time)");
    PDH_HCOUNTER frequency = counters.add(LR"(\Processor Information(_Total)\Processor Frequency)");
    PDH_HCOUNTER disk_idle = counters.add(LR"(\PhysicalDisk(*)\% Idle Time)");
    PDH_HCOUNTER disk_read = counters.add(LR"(\PhysicalDisk(*)\Disk Read Bytes/sec)");
    PDH_HCOUNTER disk_write = counters.add(LR"(\PhysicalDisk(*)\Disk Write Bytes/sec)");
    std::string processor = processor_name();
    ProcessSampler processes;
    std::map<std::uint64_t, Traffic> network;
    std::uint64_t last_sample = 0;
    std::uint64_t last_volumes = 0;
    std::uint64_t last_administration = 0;
    std::vector<Volume> volumes;
    std::vector<Service> services;
    std::vector<Session> sessions;

    State() { counters.collect(); }

    Snapshot read() {
        const auto now = GetTickCount64();
        const double seconds = last_sample == 0 ? 0.0 : static_cast<double>(now - last_sample) / 1000;
        last_sample = now;
        counters.collect();
        Snapshot result{};
        result.time = static_cast<std::int64_t>(now / 1000);
        result.processor = processor;
        const auto loads = counters.read(cores);
        for (const auto& [name, value] : loads) {
            if (name.find(L"_Total") == std::wstring::npos) {
                result.cores.push_back(value);
            }
        }
        if (const auto cpu = total(loads)) {
            result.cpu = std::clamp(*cpu, 0.0, 100.0);
        }
        result.frequency = total(counters.read(frequency));
        if (const auto idle = total(counters.read(disk_idle))) {
            result.disk_active = std::clamp(100 - *idle, 0.0, 100.0);
        }
        result.disk_read = total(counters.read(disk_read));
        result.disk_write = total(counters.read(disk_write));
        result.memory = read_memory();
        result.networks = read_networks(seconds, network);
        result.processes = processes.read(seconds);
        if (last_volumes == 0 || now - last_volumes >= 5000) {
            volumes = read_volumes();
            last_volumes = now;
        }
        if (last_administration == 0 || now - last_administration >= 3000) {
            services = read_if_permitted(read_services);
            sessions = read_if_permitted(read_sessions);
            last_administration = now;
        }
        result.volumes = volumes;
        result.services = services;
        result.sessions = sessions;
        return result;
    }
};

SystemSampler::SystemSampler() : state_(std::make_unique<State>()) {}
SystemSampler::~SystemSampler() = default;
Snapshot SystemSampler::read() { return state_->read(); }

}