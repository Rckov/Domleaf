#pragma once

#include "services/system.hpp"

#include <condition_variable>
#include <deque>
#include <functional>
#include <mutex>
#include <thread>

namespace domleaf {
class Application;
}

namespace taskmgr {

class History;
class MainPage;
class Performance;
class Processes;
class Resources;
class RunTask;
class Services;
class Settings;
class Startup;
class Strings;
class Users;

class TaskManager {
public:
    TaskManager(domleaf::Application& app, Resources& resources);
    ~TaskManager();
    void run(const std::filesystem::path& directory);

private:
    void publish(Snapshot snapshot);
    void preferences_changed(bool language_changed);
    void sample(std::stop_token stop);
    void work(std::stop_token stop);
    void post_operation(std::function<void()> operation,
                        std::function<void(std::string)> completed, bool localize_error);

    domleaf::Application& app_;
    Resources& resources_;
    std::shared_ptr<Strings> strings_;
    std::shared_ptr<RunTask> run_task_;
    std::shared_ptr<Settings> settings_;
    std::shared_ptr<MainPage> main_;
    std::shared_ptr<Processes> processes_;
    std::shared_ptr<Performance> performance_;
    std::shared_ptr<History> history_;
    std::shared_ptr<Startup> startup_;
    std::shared_ptr<Users> users_;
    std::shared_ptr<Services> services_;
    std::shared_ptr<const Snapshot> snapshot_;

    std::mutex sample_mutex_;
    std::condition_variable_any sample_ready_;
    int interval_;

    std::mutex work_mutex_;
    std::condition_variable_any work_ready_;
    std::deque<std::function<void()>> work_queue_;
    std::jthread sampler_;
    std::jthread worker_;
};

}