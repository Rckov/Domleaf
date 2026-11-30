#pragma once

#include <domleaf/diagnostics.hpp>
#include <domleaf/desktop.hpp>
#include <domleaf/dispatcher.hpp>
#include <domleaf/operation.hpp>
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
namespace detail { class ModelRuntime; }

/// Reads an embedded resource from the executable.
/// Loads memory:/path from the executable's RCDATA resources. Use an unquoted path as the RC identifier; Windows matches names without case and requires uppercase non-ASCII letters in the RC identifier. Percent-encoded UTF-8 paths are decoded; queries and fragments are ignored. Invalid URIs and missing resources return nullopt; other loading failures throw std::system_error. A custom loader can supply DLL or other resources.
/// @param uri UTF-8 memory URI identifying an executable resource.
/// @throws std::system_error If loading an existing resource fails.
/// @return Resource bytes, or an empty optional if the URI is invalid or missing.
DOMLEAF_HOST_API std::optional<std::string> load_embedded_resource(std::string_view uri);

/// Owns the UI event loop and its windows.
/// Create one application per process. Call its methods and destroy it on the creating thread except where noted. Join threads calling post() before destruction.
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

    /// Creates the process application on its owning thread.
    /// @param resources Provider for the application's pages and assets.
    explicit DOMLEAF_HOST_API Application(ResourceLoader resources = load_embedded_resource);

    /// Queries current platform capabilities.
    /// On acceptance, delivers one snapshot or cancellation on the UI thread, including during shutdown.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation get_capabilities(Completion<PlatformCapabilities> complete);

    /// Releases the application on its creating thread.
    DOMLEAF_HOST_API ~Application();

    /// Copy construction is disabled.
    Application(const Application&) = delete;

    /// Copy assignment is disabled.
    Application& operator=(const Application&) = delete;

    /// Registers a model factory for a component tag.
    /// Register each name once on the UI thread before the loop ends, including while it runs.
    /// @param tag Tag name used in markup.
    /// @param factory Creates a model for the component instance.
    DOMLEAF_HOST_API void add_component(std::string tag, Component factory);

    /// Registers a named binding converter.
    /// @param name Name of the property exposed to bindings.
    /// @param converter Function that converts the bound value.
    DOMLEAF_HOST_API void add_converter(std::string name, Converter converter);

    /// Subscribes to application diagnostics.
    /// Receives diagnostic snapshots on the UI thread until the connection is disconnected.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_diagnostic(DiagnosticHandler handler);

    /// Requests creation on the engine thread. Dropping the returned handle leaves the window open.
    /// @param options Settings for this request.
    /// @return A handle that can be used to wait for opening.
    DOMLEAF_HOST_API Window open_window(WindowOptions options);

    /// Runs the application event loop.
    /// Run once, returning when no windows or queued requests remain, or quit() is called. Exceptions from commands, posted actions and event handlers end the loop and are rethrown by run().
    DOMLEAF_HOST_API void run();

    /// Requests forced shutdown without waiting for close votes.
    DOMLEAF_HOST_API void quit();

    /// Requests an orderly exit. Completion reports false if a window vetoes closing.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation request_exit(Completion<bool> complete);

    /// Invalidates bindings that depend on the model.
    /// Notify on the UI thread. An empty property invalidates the whole object or collection. A model with no references from the engine needs no notification.
    /// @param model Model whose bindings may have changed.
    /// @param property Property name, or an empty view to invalidate the model.
    DOMLEAF_HOST_API void changed(const Model& model, std::string_view property = {});

    /// Access to the application's UI queue.
    /// @return A dispatcher borrowed from this application.
    Dispatcher& dispatcher() noexcept { return dispatcher_; }

    /// Access to the platform's launch and reveal operations.
    /// @return A service borrowed from this application.
    DesktopIntegration& desktop() noexcept { return desktop_; }

    /// Access to desktop preferences.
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
