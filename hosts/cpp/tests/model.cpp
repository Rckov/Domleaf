#include <domleaf/application.hpp>
#include <domleaf/observable_model.hpp>
#include <iostream>
#include <thread>

using namespace domleaf;

struct ModelWithTitle : ObservableModel {
    explicit ModelWithTitle(Application& app)
        : ObservableModel(app), title(define_property<std::string>("Title", "initial")) {}

    Property<std::string> title;
};

int main() {
    Application app;
    auto model = std::make_shared<ModelWithTitle>(app);
    auto title = model->title;
    bool rejected = false;
    std::thread worker([&] {
        try { title.set("other"); }
        catch (const Error& error) { rejected = error.code() == ErrorCode::wrong_thread; }
    });
    worker.join();
    if (!rejected || title.get() != "initial") {
        std::cerr << "A write from another thread must fail without changing the model.\n";
        return 1;
    }
    model.reset();
    try { title.set("late"); }
    catch (const Error& error) {
        if (error.code() == ErrorCode::disposed) return 0;
        throw;
    }
    std::cerr << "A property must reject writes after its model is destroyed.\n";
    return 1;
}
