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

int main(int argc, char** argv) {
    if (argc > 2 || (argc == 2 && std::string_view(argv[1]) != "before-run")) return 2;
    try {
        Application app([](std::string_view uri) -> std::optional<std::string> {
            if (uri == "memory:/probe.html") return "<html><body><p id='probe'>{Title}</p><template each='row in Rows'><b>{row}</b></template></body></html>";
            return std::nullopt;
        });
        if (argc == 2) {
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
            require(std::holds_alternative<std::monostate>(result) && opened == 1 && copy.client_size().has_value(), "Native opening");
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
