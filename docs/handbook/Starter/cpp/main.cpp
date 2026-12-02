#include <domleaf/application.hpp>

int main() {
    domleaf::Application app;
    app.open_window({
        .page = "memory:/Views/MainView.html",
        .title = "First window",
        .client_size = {560, 360}
    });
    app.run();
}