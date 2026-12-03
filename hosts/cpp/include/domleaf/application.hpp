#pragma once

#include <domleaf/diagnostics.hpp>
#include <domleaf/desktop.hpp>
#include <domleaf/dispatcher.hpp>
#include <domleaf/operation.hpp>
#include <domleaf/model.hpp>
#include <domleaf/window.hpp>

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>

namespace domleaf {
namespace detail { class ModelRuntime; }

/// Reads an embedded resource from the executable.
/// Loads memory:/path from the executable's RCDATA resources. Use an unquoted path as the RC identifier; Windows matches names without case and requires uppercase non-ASCII letters in the RC identifier. Percent-encoded UTF-8 paths are decoded; queries and fragments are ignored. Invalid URIs and missing resources return nullopt; other loading failures throw std::system_error. A custom loader can supply DLL or other resources.
/// @param uri UTF-8 memory URI identifying an executable resource.
/// @throws std::system_error If loading an existing resource fails.
/// @return Resource bytes, or an empty optional if the URI is invalid or missing.
DOMLEAF_HOST_API std::optional<std::string> load_embedded_resource(std::string_view uri);

/// The user interface of a process: its windows and its message loop. Create one application per process. Call its methods and destroy it on the creating thread except where noted. Join threads calling post() before destruction.
class Application final {
public:
    /// Supplies resource bytes for a URI, or nullopt if the resource is missing.
    using ResourceLoader = std::function<std::optional<std::string>(std::string_view uri)>;

    /// Initial attributes passed to a component factory.
    /// Component tags use ASCII case-insensitive matching; attribute keys are ASCII lowercase. Attributes are an initial string snapshot. Declared parameters are assigned after the factory returns.
    using Attributes = std::map<std::string, std::string, std::less<>>;

    /// Creates the model for one component instance.
    using Component = std::function<ModelPtr(const Attributes&)>;

    /// Converts a bound value for display or assignment.
    using Converter = std::function<Value(const Value&)>;

    /// Receives a diagnostic snapshot on the UI thread.
    using DiagnosticHandler = std::function<void(const Diagnostic&)>;

    /// Creates the application on the calling thread, which becomes its UI thread.
    /// @param resources Provider for the application's pages and assets.
    explicit DOMLEAF_HOST_API Application(ResourceLoader resources = load_embedded_resource);

    /// Queries currently available services on the UI thread. Cancellation or application shutdown cancels the operation. The snapshot describes this engine only.
    /// @param complete Receives availability at the time of the query. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation get_capabilities(Completion<PlatformCapabilities> complete);

    /// Releases the application on its creating thread.
    DOMLEAF_HOST_API ~Application();

    /// Copy construction is disabled.
    Application(const Application&) = delete;

    /// Copy assignment is disabled.
    Application& operator=(const Application&) = delete;

    /// Registers a model factory for a component tag. Register each tag once on the UI thread before the message loop ends. Tag matching ignores case.
    /// @param tag Component tag used in markup.
    /// @param factory Creates a model for the component instance.
    DOMLEAF_HOST_API void add_component(std::string tag, Component factory);

    /// Registers a converter that pages apply with {Value | name}; a name registers once. Call on the UI thread before the message loop ends.
    /// @param name Converter name used in markup.
    /// @param converter Function that converts the bound value.
    DOMLEAF_HOST_API void add_converter(std::string name, Converter converter);

    /// Subscribes to application diagnostics.
    /// Receives diagnostic snapshots on the UI thread until the connection is disconnected.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_diagnostic(DiagnosticHandler handler);

    /// Queues creation on the UI thread. wait_for_open observes native creation and reports resource or platform errors after submission.
    /// @param options Settings for this request.
    /// @return A handle to the pending window. Wait for opening before using its native state.
    DOMLEAF_HOST_API Window open_window(WindowOptions options);

    /// Runs until no windows or queued requests remain, quit is requested, or a failure ends the loop, then closes the windows still open.
    DOMLEAF_HOST_API void run();

    /// Requests that the message loop end, closing all windows. Call on the UI thread before the loop ends; from another thread, use Dispatcher::post. This does not interrupt the current callback or release the application.
    DOMLEAF_HOST_API void quit();

    /// Requests graceful exit on the UI thread. A veto returns false. Forced shutdown cancels the operation.
    /// @param complete Receives true if the exit commits, or false if a window vetoes it. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation request_exit(Completion<bool> complete);

    /// Invalidates bindings that depend on the model.
    /// Notify on the UI thread. An empty property invalidates the whole object or collection. A model with no references from the engine needs no notification.
    /// @param model Model whose bindings may have changed.
    /// @param property Property name, or an empty view to invalidate the model.
    DOMLEAF_HOST_API void changed(const Model& model, std::string_view property = {});

    /// Schedules work on the application thread.
    /// @return A dispatcher borrowed from this application.
    Dispatcher& dispatcher() noexcept { return dispatcher_; }

    /// Access to the platform's URI and storage-item handlers.
    /// @return A service borrowed from this application.
    DesktopIntegration& desktop() noexcept { return desktop_; }

    /// Current platform preferences and change notifications.
    /// @return A service borrowed from this application.
    PlatformPreferences& preferences() noexcept { return preferences_; }

private:
    friend class Dispatcher;
    friend class Window;
    friend class WindowDialogs;
    friend class StorageFile;
    friend class DesktopIntegration;
    friend class PlatformPreferences;
    friend class detail::ModelRuntime;
    struct State;
    std::unique_ptr<State> state_;
    Dispatcher dispatcher_;
    DesktopIntegration desktop_{*this};
    PlatformPreferences preferences_{*this};
};

}
