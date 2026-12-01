#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <domleaf/application.hpp>
#include <domleaf/list_model.hpp>
#include <iostream>
#include <stdexcept>
#include <thread>

using namespace domleaf;

static void require(bool condition, const char* message) {
    if (!condition) throw std::runtime_error(message);
}

class TestModel final : public ObservableModel {
public:
    explicit TestModel(Application& app) : ObservableModel(app),
        title(define_property<std::string>("Title", "initial")),
        rows(std::make_shared<ListModel<std::string>>(app, std::vector<std::string>{"row1"})) {
        define_computed("Rows", [this] { return rows; });
    }
    Property<std::string> title;
    std::shared_ptr<ListModel<std::string>> rows;
};

struct FirstFailure {};
struct ClosedFailure {};

static void shutdown_failure(Application& app, bool posted) {
    const std::string title = "Domleaf shutdown " + std::to_string(GetCurrentProcessId());
    auto first = app.open_window({.page = "memory:/probe.html", .title = title + " custom", .chrome = WindowChrome::custom,
        .initial_state = WindowState::minimized});
    auto second = app.open_window({.page = "memory:/probe.html", .title = title + " native", .initial_state = WindowState::maximized});
    std::optional<CloseDeferral> deferral;
    bool inactive = false;
    int a = 0, b = 0;
    auto on_first = first.on_closed([&] {
        ++a;
        try { if (deferral) deferral->cancel_close(); }
        catch (const Error& error) { inactive = error.code() == ErrorCode::invalid_state; }
        throw ClosedFailure{};
    });
    auto on_second = second.on_closed([&] { ++b; throw ClosedFailure{}; });
    auto on_closing = first.on_closing([&](ClosingEventArgs& args) {
        deferral.emplace(args.get_deferral());
        app.dispatcher().post([&] { if (posted) throw FirstFailure{}; app.quit(); });
    });
    second.wait_for_open([&](Result<void> result) {
        require(std::holds_alternative<std::monostate>(result), "Second window failed");
        require(first.state() == WindowState::minimized && second.state() == WindowState::maximized, "Initial window states");
        const auto custom = FindWindowA(nullptr, (title + " custom").c_str());
        const auto native = FindWindowA(nullptr, (title + " native").c_str());
        require(custom && native, "Missing test windows");
        ShowWindow(custom, SW_RESTORE);
        ShowWindow(native, SW_RESTORE);
        auto top_inset = [](HWND window) {
            POINT origin{};
            RECT bounds{};
            require(ClientToScreen(window, &origin) && GetWindowRect(window, &bounds), "Window frame measurement");
            return origin.y - bounds.top;
        };
        require(top_inset(native) > top_inset(custom), "Native title bar missing");
        first.request_close([](Result<bool>) {});
    });
    bool correct = false;
    try { app.run(); }
    catch (const FirstFailure&) { correct = posted; }
    catch (const ClosedFailure&) { correct = !posted; }
    require(correct && inactive && a == 1 && b == 1 && first.lifecycle() == WindowLifecycle::closed
        && second.lifecycle() == WindowLifecycle::closed, "Shutdown exception or lifecycle");
}

static void deferred_document(Application& app, std::string_view mode) {
    const bool veto = mode == "defer-veto";
    const bool shutdown = mode == "defer-stop";
    const bool fail = mode == "defer-fail";
    const bool direct = mode == "defer-direct";
    const bool opens = veto;
    const bool owner_veto = veto || direct || fail;
    auto owner = app.open_window({.page = "memory:/probe.html"});
    std::optional<Window> child;
    std::optional<Connection> opened;
    int opens_seen = 0, waits = 0, close_results = 0, dom_calls = 0, dom_results = 0, requested = 0;
    auto closing = owner.on_closing([&](ClosingEventArgs& args) {
        if (shutdown) { app.quit(); return; }
        if (owner_veto) args.cancel();
    });
    owner.wait_for_open([&](Result<void>) {
        owner.request_close([&](Result<bool> result) {
            if (shutdown) require(std::get<CancellationReason>(result) == CancellationReason::application_stopping, "Close shutdown");
            else require(std::get<bool>(result) == !owner_veto, "Owner close decision");
            ++close_results;
        });
        child = app.open_window({.page = fail ? "memory:/missing" : "memory:/probe.html", .owner = owner});
        opened.emplace(child->on_opened([&] { ++opens_seen; }));
        child->wait_for_open([&](Result<void> result) {
            if (opens) require(std::holds_alternative<std::monostate>(result), "Child did not open");
            else if (fail) require(std::holds_alternative<Error>(result), "Expected creation error");
            else require(std::get<CancellationReason>(result) == (shutdown ? CancellationReason::application_stopping :
                direct ? CancellationReason::requested : CancellationReason::owner_closed), "Wrong opening cancellation");
            ++waits;
        });
        auto canceled = child->update_dom<int>([](Document&) { throw std::runtime_error("Canceled action ran"); return 0; },
            [&](Result<int> result) { require(std::get<CancellationReason>(result) == CancellationReason::requested, "Requested cancellation"); ++requested; });
        canceled.cancel();
        for (int i = 0; i < 2; ++i) {
            child->update_dom<int>([&, i](Document& doc) {
                require(opens_seen == 1 && dom_calls++ == i && doc.query_selector("#probe").has_value(), "DOM order or scope");
                return i;
            }, [&, i](Result<int> result) {
                if (opens) require(std::get<int>(result) == i, "DOM result");
                else require(std::get<CancellationReason>(result) == (shutdown ? CancellationReason::application_stopping :
                    CancellationReason::owner_closed), "Wrong DOM cancellation");
                if (++dom_results == 2 && owner_veto) app.dispatcher().post([&] { app.quit(); });
            });
        }
        if (direct) child->request_close([](Result<bool>) {});
    });
    app.run();
    require(opens_seen == int(opens) && waits == 1 && close_results == 1 && dom_calls == (opens ? 2 : 0)
        && dom_results == 2 && requested == 1, "Deferred operation counts");
}

int main(int argc, char** argv) {
    if (argc > 2) return 2;
    try {
        Application app([](std::string_view uri) -> std::optional<std::string> {
            if (uri == "memory:/probe.html") return "<html><body><p id='probe'>{Title}</p><template each='row in Rows'><b>{row}</b></template></body></html>";
            return std::nullopt;
        });
        if (argc == 2) {
            const std::string_view mode(argv[1]);
            if (mode == "posted-failure" || mode == "closed-failure") { shutdown_failure(app, mode == "posted-failure"); return 0; }
            if (mode.starts_with("defer-")) { deferred_document(app, mode); return 0; }
            if (mode != "before-run") return 2;
            auto pending = app.open_window({.page = "memory:/probe.html"});
            int canceled = 0;
            pending.wait_for_open([&](Result<void> result) {
                if (std::get<CancellationReason>(result) == CancellationReason::application_stopping) ++canceled;
            });
            auto event = pending.on_opened([] { throw std::runtime_error("Opened after Quit"); });
            app.quit();
            app.run();
            require(canceled == 1 && pending.lifecycle() == WindowLifecycle::closed, "Pre-run shutdown");
            std::cout << "PASS C++ Quit then first Run without native opening\n";
            return 0;
        }
        auto doomed = std::make_shared<TestModel>(app);
        auto stale_property = doomed->title;
        doomed.reset();
        try { stale_property.set("late"); throw std::runtime_error("Expired property accepted"); }
        catch (const Error& e) { require(e.code() == ErrorCode::disposed, "Expired property error"); }
        auto model = std::make_shared<TestModel>(app);
        for (auto options : {
            WindowOptions{.page = "memory:/probe.html", .data_context = model, .chrome = static_cast<WindowChrome>(99)},
            WindowOptions{.page = "memory:/probe.html", .data_context = model, .initial_state = static_cast<WindowState>(-1)},
            WindowOptions{.page = "memory:/probe.html", .data_context = model, .initial_state = static_cast<WindowState>(256)}}) {
            try { app.open_window(std::move(options)); throw std::runtime_error("Unknown window enum accepted"); }
            catch (const Error& error) { require(error.code() == ErrorCode::invalid_argument, "Wrong window enum error"); }
        }
        require(model.use_count() == 1, "Rejected window retained its model");
        auto window = app.open_window({.page = "memory:/probe.html", .data_context = model, .title = "Domleaf C++ window"});
        const auto copy = window;
        require(!copy.client_size() && copy.lifecycle() == WindowLifecycle::opening, "Initial window state");
        int opened = 0, closed = 0, decisions = 0, successes = 0;
        bool dom = false, waited = false, worker_waited = false;
        const auto ui_thread = std::this_thread::get_id();
        std::thread subscriber([&] {
            copy.wait_for_open([&](Result<void> result) {
                worker_waited = std::this_thread::get_id() == ui_thread && std::holds_alternative<std::monostate>(result);
            });
        });
        subscriber.join();
        auto first = window.on_closed([&] { ++closed; });
        auto second = copy.on_closed([&] { ++closed; });
        auto removed = copy.on_closed([] { throw std::runtime_error("Disconnected subscription fired"); });
        removed.disconnect();
        auto opening = copy.on_opened([&] { ++opened; });
        auto closing = window.on_closing([&](ClosingEventArgs& args) {
            if (++decisions == 1) {
                auto deferred = std::make_shared<CloseDeferral>(args.get_deferral());
                app.dispatcher().post([deferred] {
                    deferred->cancel_close();
                    std::thread worker([deferred] { deferred->complete(); deferred->complete(); });
                    worker.join();
                });
            }
        });
        auto stale = app.open_window({.page = "memory:/probe.html", .data_context = model});
        auto early = stale.request_close([&](Result<bool> result) {
            require(std::holds_alternative<CancellationReason>(result), "Canceled waiter ran");
        });
        early.cancel();
        auto canceled_open = stale.wait_for_open([](Result<void> result) {
            require(std::get<CancellationReason>(result) == CancellationReason::requested, "Early close did not stop creation");
        });
        copy.wait_for_open([&](Result<void> result) {
            require(std::holds_alternative<std::monostate>(result) && opened == 1 && copy.client_size().has_value() && copy.state() == WindowState::normal, "Native opening");
            waited = true;
            bool rejected = false;
            std::thread worker([&] {
                try { model->title.set("invalid"); } catch (const Error& e) { rejected = e.code() == ErrorCode::wrong_thread; }
            });
            worker.join();
            require(rejected && model->title.get() == "initial", "Wrong-thread mutation");
            model->title.set("Windows");
            model->rows->insert(1, "row2");
            model->rows->replace(0, "changed");
            copy.update_dom<std::string>([](Document& doc) {
                auto rows = doc.query_selector_all("b");
                require(rows.size() == 2 && rows[0].text() == "changed" && rows[1].text() == "row2", "List mutation did not update DOM");
                return doc.query_selector("#probe")->text();
            },
            [&](Result<std::string> value) {
                require(std::get<std::string>(value) == "Windows", "DOM result");
                dom = true;
                window.request_close([&](Result<bool> refused) {
                    require(!std::get<bool>(refused) && copy.lifecycle() == WindowLifecycle::open, "Deferred veto");
                    auto done = [&](Result<bool> result) {
                        require(std::get<bool>(result) && closed == 2, "Close did not commit");
                        ++successes;
                    };
                    copy.request_close(done);
                    window.request_close(done);
                });
            });
        });
        app.run();
        require(opened == 1 && closed == 2 && decisions == 2 && successes == 2 && dom && waited && worker_waited, "Window lifecycle");
        std::cout << "PASS C++20 window copy, independent connections, DOM, worker deferral and joined close\n";
    } catch (const std::exception& error) { std::cerr << error.what() << '\n'; return 1; }
}
