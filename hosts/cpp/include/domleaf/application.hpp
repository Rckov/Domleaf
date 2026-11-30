#pragma once

#include <domleaf/diagnostics.hpp>
#include <domleaf/model.hpp>
#include <domleaf/window.hpp>

#include <cstddef>
#include <concepts>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <variant>
#include <utility>
#include <vector>

namespace domleaf {

// Loads memory:/path from the executable's RCDATA resources. Use an unquoted path as
// the RC identifier; Windows matches names without case and requires uppercase non-ASCII
// letters in the RC identifier. Percent-encoded UTF-8 paths are decoded; queries and
// fragments are ignored. Invalid URIs and missing resources return nullopt; other loading
// failures throw std::system_error. A custom loader can supply DLL or other resources.
DOMLEAF_HOST_API std::optional<std::string> load_embedded_resource(std::string_view uri);

// Create one application per process. Call its methods and destroy it on the creating thread
// except where noted. Join threads calling post() before destruction.
class Application final {
public:
    // Return page or resource bytes for the given URI, or nullopt if it is missing.
    using ResourceLoader = std::function<std::optional<std::string>(std::string_view uri)>;
    // Component tags use ASCII case-insensitive matching; attribute keys are ASCII lowercase.
    // Attributes are an initial string snapshot. Declared parameters are assigned after the factory returns.
    using Attributes = std::map<std::string, std::string, std::less<>>;
    using Component = std::function<ModelPtr(const Attributes&)>;
    using Converter = std::function<Value(const Value&)>;
    using ProblemHandler = std::function<void(std::string_view)>;
    using ClosedHandler = std::function<void(WindowId)>;
    using ClipboardResult = std::variant<std::optional<std::string>, Error>;
    using ClipboardHandler = std::function<void(ClipboardResult)>;

    explicit DOMLEAF_HOST_API Application(ResourceLoader resources = load_embedded_resource);
    DOMLEAF_HOST_API ~Application();
    Application(const Application&) = delete;
    Application& operator=(const Application&) = delete;

    // Register each name once on the UI thread before the loop ends, including while it runs.
    DOMLEAF_HOST_API void add_component(std::string tag, Component factory);
    DOMLEAF_HOST_API void add_converter(std::string name, Converter converter);
    // Replace or clear the handler for binding and resource errors.
    DOMLEAF_HOST_API void on_problem(ProblemHandler handler);
    // Receives windows that close individually or could not open. quit() skips this notification.
    DOMLEAF_HOST_API void on_window_closed(ClosedHandler handler);

    // The URI is both the resource to open and the base URI for relative references.
    // The engine retains the root until it closes the page or discards the pending open.
    DOMLEAF_HOST_API WindowId show(std::string_view uri, ModelPtr root = {}, const WindowOptions& options = {});
    DOMLEAF_HOST_API void close(WindowId window);
    // Both operations complete on the UI thread. A read returns UTF-8, nullopt when no
    // plain text is offered, or Error. A successful write returns nullopt. The window
    // closing or the loop ending discards outstanding handlers, as for update_dom().
    DOMLEAF_HOST_API void get_clipboard_text(WindowId window, ClipboardHandler complete);
    // Copies UTF-8 text before returning. Embedded NUL is invalid. Without a completion
    // handler, clipboard write failures go to the application's problem handler.
    DOMLEAF_HOST_API void set_clipboard_text(WindowId window, std::string_view text, ClipboardHandler complete = {});
    // Always queued on the UI thread. Closed windows discard the callback. Document and
    // node access expire when it returns; exceptions end run() like other posted actions.
    DOMLEAF_HOST_API void update_dom(WindowId window, std::function<void(Document&)> action);
    // Run once, returning when no windows or queued requests remain, or quit() is called.
    // Exceptions from commands, posted actions and event handlers end the loop
    // and are rethrown by run().
    DOMLEAF_HOST_API void run();
    DOMLEAF_HOST_API void quit();

    // Notify on the UI thread. An empty property invalidates the whole object or collection.
    // A model with no references from the engine needs no notification.
    DOMLEAF_HOST_API void changed(const Model& model, std::string_view property = {});
    // Queue work from any thread. An empty action throws std::invalid_argument.
    // Returns false for valid work once the UI loop has ended.
    // Accepted work still pending when the loop ends is discarded.
    DOMLEAF_HOST_API bool post(std::function<void()> action);

private:
    struct State;
    std::unique_ptr<State> state_;
};

}