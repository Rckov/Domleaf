#include "task_manager.hpp"

#include "pages/controls.hpp"
#include "pages/history.hpp"
#include "pages/main_page.hpp"
#include "pages/performance.hpp"
#include "pages/processes.hpp"
#include "pages/run_task.hpp"
#include "pages/services.hpp"
#include "pages/settings.hpp"
#include "pages/startup.hpp"
#include "pages/users.hpp"
#include "services/resources.hpp"

#include <objbase.h>

#include <algorithm>
#include <chrono>

namespace taskmgr {
namespace {

Value sum(std::optional<double> left, std::optional<double> right) {
    return left && right ? Value(*left + *right) : Value{};
}

std::optional<double> total(const std::vector<Network>& networks, std::optional<double> Network::*direction) {
    std::optional<double> result;
    for (const auto& network : networks) {
        if (const auto bytes = network.*direction) {
            result = result.value_or(0) + *bytes;
        }
    }
    return result;
}

struct OperationApartment {
    HRESULT status = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ~OperationApartment() { if (SUCCEEDED(status)) { CoUninitialize(); } }
};

std::string operation_error(const std::error_code& error, const Strings* strings) {
    if (strings) {
        switch (error.value()) {
        case ERROR_ACCESS_DENIED:
            return strings->lookup("ErrorDenied");
        case ERROR_NOT_FOUND:
        case ERROR_INVALID_PARAMETER:
        case ERROR_SERVICE_DOES_NOT_EXIST:
            return strings->lookup("ErrorGone");
        case ERROR_TIMEOUT:
            return strings->lookup("ErrorTimeout");
        }
    }
    const auto message = error.message();
    const auto length = static_cast<int>(message.size());
    const int size = MultiByteToWideChar(CP_ACP, 0, message.data(), length, nullptr, 0);
    std::wstring decoded(size, L'\0');
    MultiByteToWideChar(CP_ACP, 0, message.data(), length, decoded.data(), size);
    return utf8(decoded);
}

}

TaskManager::TaskManager(domleaf::Application& app, Resources& resources)
    : app_(app), resources_(resources), strings_(std::make_shared<Strings>(resources)),
      run_task_(std::make_shared<RunTask>(app, [this](std::string target, bool elevated) {
          post_operation([target = std::move(target), elevated] { open_target(target, elevated); },
                         [model = run_task_](std::string error) { model->complete(std::move(error)); }, false);
      })),
      settings_(std::make_shared<Settings>(app, resources, strings_, resources.load_settings(),
                                          [this](bool language_changed) { preferences_changed(language_changed); })),
      main_(std::make_shared<MainPage>(app, strings_, settings_, run_task_)),
      performance_(std::make_shared<Performance>(app, strings_)),
      history_(std::make_shared<History>(app, strings_)),
      startup_(std::make_shared<Startup>(app, strings_)), interval_(settings_->preferences().interval) {
    const auto post = [this](std::function<void()> operation, std::function<void(std::string)> completed) {
        post_operation(std::move(operation), std::move(completed), true);
    };
    processes_ = std::make_shared<Processes>(app, strings_, run_task_, post);
    users_ = std::make_shared<Users>(app, strings_, post);
    services_ = std::make_shared<Services>(app, strings_, post);

    for (const auto& [tag, page] : std::initializer_list<std::pair<const char*, ModelPtr>>{
             {"taskmgr-processes", processes_}, {"taskmgr-performance", performance_},
             {"taskmgr-history", history_}, {"taskmgr-startup", startup_}, {"taskmgr-users", users_},
             {"taskmgr-services", services_}, {"taskmgr-settings", settings_},
             {"taskmgr-tests", std::make_shared<Controls>(app, strings_)}}) {
        app_.add_component(tag, [page](const auto&) { return page; });
    }
    add_converters(app_, resources_, *strings_, settings_->preferences());
}

TaskManager::~TaskManager() {
    sampler_.request_stop();
    worker_.request_stop();
}

void TaskManager::run(const std::filesystem::path& directory) {
    app_.show("memory:/Views/MainView.html", main_, {
        .title = "Taskmgr",
        .width = 1280,
        .height = 800,
        .min_width = 1040,
        .min_height = 640,
        .chrome = domleaf::WindowChrome::custom,
        .icon_path = utf8((directory / L"Taskmgr.ico").native()),
    });
    sampler_ = std::jthread([this](std::stop_token stop) { sample(stop); });
    worker_ = std::jthread([this](std::stop_token stop) { work(stop); });
    app_.run();
}

void TaskManager::preferences_changed(bool language_changed) {
    {
        std::lock_guard lock(sample_mutex_);
        interval_ = settings_->preferences().interval;
    }
    sample_ready_.notify_one();
    if (language_changed) {
        app_.changed(*strings_);
        startup_->refresh();
        if (snapshot_) {
            users_->update(snapshot_->sessions);
        }
        services_->refresh();
    }
}

void TaskManager::publish(Snapshot next) {
    const auto previous = std::move(snapshot_);
    snapshot_ = std::make_shared<const Snapshot>(std::move(next));
    const auto& reading = *snapshot_;
    std::vector<std::wstring> paths;
    for (const auto& process : reading.processes) {
        if (process.path) {
            paths.push_back(folded(*process.path));
        }
    }
    std::ranges::sort(paths);
    resources_.forget_icons(paths);
    const auto& memory = reading.memory;
    const auto used = memory.total - memory.available;
    const auto load = static_cast<double>(used) / static_cast<double>(memory.total) * 100;
    const auto downloaded = total(reading.networks, &Network::download);
    const auto uploaded = total(reading.networks, &Network::upload);

    auto memory_model = record({{"Used", used}, {"Load", load}, {"Total", memory.total},
                                {"Available", memory.available}, {"Cache", memory.cache},
                                {"Committed", memory.committed}, {"CommitLimit", memory.commit_limit},
                                {"PagedPool", memory.paged}, {"NonPagedPool", memory.nonpaged},
                                {"Threads", memory.threads}, {"Handles", memory.handles}});
    std::vector<Value> volumes;
    for (const auto& volume : reading.volumes) {
        volumes.emplace_back(record({{"Name", volume.name}, {"Load", volume.load}}));
    }
    const auto count = [](std::size_t size) { return record({{"Count", static_cast<std::int64_t>(size)}}); };
    auto latest = record({
        {"Time", reading.time}, {"Processor", reading.processor}, {"Cpu", nullable(reading.cpu)},
        {"Frequency", nullable(reading.frequency)}, {"Cores", list({reading.cores.begin(), reading.cores.end()})},
        {"Memory", memory_model}, {"DiskActive", nullable(reading.disk_active)}, {"DiskRead", nullable(reading.disk_read)},
        {"DiskWrite", nullable(reading.disk_write)}, {"DiskRate", sum(reading.disk_read, reading.disk_write)},
        {"Volumes", list(std::move(volumes))}, {"Networks", count(reading.networks.size())},
        {"Download", nullable(downloaded)}, {"Upload", nullable(uploaded)},
        {"Processes", count(reading.processes.size())}, {"Services", count(reading.services.size())},
    });
    main_->set_process_count(static_cast<std::int64_t>(reading.processes.size()));
    performance_->update(latest, reading, load, number(sum(downloaded, uploaded)));
    processes_->update(snapshot_, latest);
    history_->update(reading.processes, previous ? std::span<const Process>(previous->processes) : std::span<const Process>{});
    services_->update(snapshot_, std::move(latest));
    users_->update(reading.sessions);
}

void TaskManager::sample(std::stop_token stop) {
    try {
        SystemSampler sampler;
        while (!stop.stop_requested()) {
            const auto started = std::chrono::steady_clock::now();
            auto reading = sampler.read();
            if (!app_.post([this, reading = std::move(reading)]() mutable { publish(std::move(reading)); })) {
                return;
            }
            std::unique_lock lock(sample_mutex_);
            int interval;
            do {
                interval = interval_;
            } while (sample_ready_.wait_until(lock, stop, started + std::chrono::milliseconds(interval),
                                               [&] { return interval != interval_; }));
        }
    } catch (...) {
        app_.post([error = std::current_exception()] { std::rethrow_exception(error); });
    }
}

void TaskManager::work(std::stop_token stop) {
    OperationApartment apartment;
    if (FAILED(apartment.status)) {
        app_.post([status = apartment.status] {
            throw std::system_error(static_cast<int>(status), std::system_category(), "Initialize the Taskmgr worker apartment");
        });
        return;
    }
    while (!stop.stop_requested()) {
        std::function<void()> action;
        {
            std::unique_lock lock(work_mutex_);
            if (!work_ready_.wait(lock, stop, [this] { return !work_queue_.empty(); }) || stop.stop_requested()) {
                return;
            }
            action = std::move(work_queue_.front());
            work_queue_.pop_front();
        }
        action();
    }
}

void TaskManager::post_operation(std::function<void()> operation,
                                 std::function<void(std::string)> completed, bool localize_error) {
    {
        std::lock_guard lock(work_mutex_);
        work_queue_.push_back([this, operation = std::move(operation), completed = std::move(completed), localize_error] {
            std::exception_ptr error;
            try {
                operation();
            } catch (...) {
                error = std::current_exception();
            }
            app_.post([this, error, completed, localize_error] {
                if (!error) {
                    completed({});
                    return;
                }
                try {
                    std::rethrow_exception(error);
                } catch (const std::system_error& failure) {
                    completed(operation_error(failure.code(), localize_error ? strings_.get() : nullptr));
                }
            });
        });
    }
    work_ready_.notify_one();
}

}