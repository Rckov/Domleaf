#pragma once

#include "windows.hpp"

#include <map>
#include <optional>
#include <vector>

namespace taskmgr {

struct ProcessId {
    DWORD pid;
    std::optional<std::int64_t> created;
    auto operator<=>(const ProcessId&) const = default;
};

struct Owner {
    DWORD session;
    std::string user;
};

struct Process {
    ProcessId id;
    std::string name;
    std::optional<std::string> path;
    std::optional<Owner> owner;
    std::optional<std::int64_t> threads;
    std::optional<std::int64_t> memory;
    std::optional<std::int64_t> cpu_ticks;
    std::optional<std::int64_t> read;
    std::optional<std::int64_t> written;
    std::optional<double> cpu;
    std::optional<double> io_rate;
    bool hung = false;
};

struct Service {
    std::string name;
    std::string display_name;
    DWORD state;
    DWORD pid;
};

struct Session {
    DWORD id;
    std::string user;
    std::string station;
    int state;
};

struct StartupEntry {
    std::string name;
    std::string command;
    std::string scope;
};

struct Memory {
    std::int64_t total, available, cache, committed, commit_limit, paged, nonpaged, handles, threads;
};

struct Volume {
    std::string name;
    double load;
};

struct Network {
    std::optional<double> download, upload;
};

struct Snapshot {
    std::int64_t time;
    std::string processor;
    std::optional<double> cpu, frequency, disk_active, disk_read, disk_write;
    std::vector<double> cores;
    Memory memory;
    std::vector<Volume> volumes;
    std::vector<Network> networks;
    std::vector<Process> processes;
    std::vector<Service> services;
    std::vector<Session> sessions;
};

class SystemSampler {
public:
    SystemSampler();
    ~SystemSampler();
    Snapshot read();

private:
    struct State;
    std::unique_ptr<State> state_;
};

std::vector<StartupEntry> read_startup();
void open_target(std::string_view target, bool elevated = false);
void end_process(ProcessId id);
void disconnect_session(DWORD session);
void logoff_session(DWORD session);
enum class ServiceAction { start, stop, restart };
void change_service(std::string_view name, ServiceAction action);

}