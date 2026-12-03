#pragma once

#include <domleaf/model.hpp>
#include <domleaf/dialogs.hpp>
#include <domleaf/operation.hpp>
#include <optional>
#include <atomic>
#include <thread>

namespace domleaf {
/// Application-assigned window identifier.
using WindowId = std::uint64_t;

/// Who draws the frame and title bar of a window.
enum class WindowChrome {
    /// The system draws them.
    native,

    /// The page draws them with data-window-drag and data-window-action elements.
    custom
};

/// Presentation of the native window.
enum class WindowState {
    /// Displays the window at its restored size.
    normal,

    /// Minimizes the window.
    minimized,

    /// Expands the window to the available work area.
    maximized
};

/// Lifecycle of a window handle on its application thread.
enum class WindowLifecycle {
    /// The application accepted the request to create the window.
    opening,

    /// The native window has opened.
    open,

    /// A close decision is outstanding.
    close_pending,

    /// The window is closed or its creation was canceled.
    closed,

    /// The native window could not open.
    failed
};

/// A width and height in CSS pixels.
struct Size {
    double width, ///< Horizontal extent in CSS pixels.

           height; ///< Vertical extent in CSS pixels.

    /// Tests the values for equality.
    /// @return True when both dimensions match.
    bool operator==(const Size&) const = default;
};
class Application;
class Clipboard;
class WindowDialogs;

/// Owns one event subscription. Destroying it drops the subscription.
class Connection final {
public:
    /// Copy construction is disabled.
    Connection(const Connection&) = delete;

    /// Copy assignment is disabled.
    Connection& operator=(const Connection&) = delete;

    /// Transfers a subscription from another connection.
    Connection(Connection&&) noexcept = default;

    /// Replaces this subscription with the source subscription.
    /// @return This connection.
    Connection& operator=(Connection&&) noexcept = default;

    /// Stops subsequent notifications to this handler.
    /// Explicit disconnect is UI-affine. Destruction on another thread drops only the slot.
    /// @throws Error If called outside the owning thread.
    void disconnect() {
        if (std::this_thread::get_id() != thread_) throw Error(ErrorCode::wrong_thread, "Disconnect requires the UI thread.");
        slot_.reset();
    }
private:
    friend class Window;
    friend class Application;
    friend class PlatformPreferences;
    explicit Connection(std::shared_ptr<void> slot) : slot_(std::move(slot)) {}
    std::shared_ptr<void> slot_;
    std::thread::id thread_ = std::this_thread::get_id();
};

namespace detail { struct CloseDecision; }
class ClosingEventArgs;

/// Completes a deferred close decision once. Completion and destruction are safe on any thread.
class CloseDeferral final {
public:
    /// Copy construction is disabled.
    CloseDeferral(const CloseDeferral&) = delete;

    /// Copy assignment is disabled.
    CloseDeferral& operator=(const CloseDeferral&) = delete;

    /// Transfers responsibility for completing the deferral.
    /// @param other Handle to move from.
    CloseDeferral(CloseDeferral&& other) noexcept : decision_(other.decision_.exchange({})) {}

    /// Completes the outstanding deferral.
    DOMLEAF_HOST_API ~CloseDeferral();

    /// Releases this deferral. Repeated calls have no further effect.
    DOMLEAF_HOST_API void complete();

    /// Records a veto before completing the deferral.
    DOMLEAF_HOST_API void cancel_close() const;
private:
    friend class ClosingEventArgs;
    explicit CloseDeferral(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::atomic<std::shared_ptr<detail::CloseDecision>> decision_;
};

/// A window's pending close decision. A deferral keeps the decision open after the event handler returns.
class ClosingEventArgs final {
public:
    /// Vetoes this close attempt on the UI thread.
    DOMLEAF_HOST_API void cancel() const;

    /// Acquire on the UI thread during the synchronous event. Complete on any thread.
    /// @return A deferral the caller must complete or destroy.
    DOMLEAF_HOST_API CloseDeferral get_deferral() const;
private:
    friend class Application;
    explicit ClosingEventArgs(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::shared_ptr<detail::CloseDecision> decision_;
};

/// A UI-thread handle to a window. Native size and state are absent before opening. Read-only snapshots remain available after closure.
class Window final {
public:
    /// Identifier assigned to the window by its application.
    /// @return The identifier assigned at creation.
    DOMLEAF_HOST_API WindowId id() const;

    /// Registers a handler for the event raised after the native window opens.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_opened(std::function<void()> handler) const;

    /// Registers a handler that runs once after destruction of a window that successfully opened, including force shutdown.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_closed(std::function<void()> handler) const;

    /// Registers a handler for the event raised on the UI thread to collect the window's close decision.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_closing(std::function<void(ClosingEventArgs&)> handler) const;

    /// Registers a handler for the event raised when the client area changes size. The handler receives the previous and current sizes.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_size_changed(std::function<void(Size, Size)> handler) const;

    /// Registers a handler for the event raised when the native presentation changes. The handler receives the previous and current states.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_state_changed(std::function<void(WindowState, WindowState)> handler) const;

    /// Waits for native opening. This method can be called from another thread.
    /// @param complete Runs when the native window opens. Canceling the wait leaves the opening request in place. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation wait_for_open(Completion<void> complete) const;

    /// The creation and closure state observed on the UI thread.
    /// @return The last known lifecycle state.
    DOMLEAF_HOST_API WindowLifecycle lifecycle() const;

    /// Current client area in CSS pixels, or an empty optional before a native size is available.
    /// @return CSS pixel dimensions, or an empty optional before opening.
    DOMLEAF_HOST_API std::optional<Size> client_size() const;

    /// Observed native presentation, or an empty optional before the first snapshot.
    /// @return The state, or an empty optional before opening.
    DOMLEAF_HOST_API std::optional<WindowState> state() const;

    /// Caption displayed by the platform.
    /// @return The title in UTF-8.
    DOMLEAF_HOST_API std::string title() const;

    /// Changes the window caption.
    /// @param title New caption in UTF-8.
    DOMLEAF_HOST_API void set_title(std::string title) const;

    /// Requests a new size in CSS pixels on the UI thread. client_size changes after OS confirmation.
    /// @param size Requested client dimensions in CSS pixels.
    DOMLEAF_HOST_API void resize(Size size) const;

    /// Requests a state transition on the UI thread. The observed state tracks the OS-confirmed value.
    /// @param state Requested presentation of the native window.
    DOMLEAF_HOST_API void set_state(WindowState state) const;

    /// Requests closure on the UI thread. Concurrent requests share the decision. Forced shutdown cancels pending requests.
    /// @param complete Receives true if closing commits, or false if an affected window vetoes it. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation request_close(Completion<bool> complete) const;

    /// Dialogs owned by this window.
    /// @return A window-bound dialog service.
    DOMLEAF_HOST_API WindowDialogs dialogs() const;

    /// Access to the system's text clipboard on this window's UI thread.
    /// @return A window-bound clipboard service.
    DOMLEAF_HOST_API Clipboard clipboard() const;

    /// Resource address of the window's initial document.
    /// @return The resource address used at creation.
    DOMLEAF_HOST_API std::string page() const;

    /// Root model used by bindings in the page.
    /// @return Shared ownership of the root, or an empty pointer for an unbound page.
    DOMLEAF_HOST_API ModelPtr data_context() const;

    /// Looks up the owner.
    /// @return The owning window, or an empty optional for an independent window.
    DOMLEAF_HOST_API std::optional<Window> owner() const;

    /// Runs a function on the UI thread with access to the window's document. Copy any data needed after the callback returns.
    /// @tparam T Successful result type.
    /// @tparam Action Callable type.
    /// @param action Work to perform while the document is available.
    /// @param complete Receives the callback's result, cancellation reason or error on the UI thread.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    template<class T = void, class Action>
    Operation update_dom(Action action, Completion<std::type_identity_t<T>> complete) const {
        if (!complete) throw Error(ErrorCode::invalid_argument, "Missing DOM completion.");
        return with_document( [action = std::move(action), complete = std::move(complete)](Result<Document*> result) mutable {
            if (auto* reason = std::get_if<CancellationReason>(&result)) complete(*reason);
            else if (auto* error = std::get_if<Error>(&result)) complete(*error);
            else complete(detail::invocation_result([&]() -> T { return std::invoke(action, *std::get<Document*>(result)); }));
        });
    }
private:
    friend class Application;
    friend class Clipboard;
    friend class WindowDialogs;
    DOMLEAF_HOST_API Operation get_clipboard_text(Completion<std::optional<std::string>> complete) const;
    DOMLEAF_HOST_API Operation set_clipboard_text(std::string_view value, Completion<void> complete) const;
    struct Data;
    explicit Window(std::shared_ptr<Data> data) : data_(std::move(data)) {}
    DOMLEAF_HOST_API Application& application() const;
    DOMLEAF_HOST_API Operation with_document(Completion<Document*> complete) const;
    std::shared_ptr<Data> data_;
};

/// Plain text on the system clipboard associated with an open window. A pending operation is canceled when the window closes or the event loop ends. Cancellation ends the wait with a typed reason.
class Clipboard final {
public:
    /// Reads plain text from the clipboard.
    /// @param complete Receives the text, an empty string for empty text, or an empty optional if no text format is available. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    Operation get_text(Completion<std::optional<std::string>> complete) const {
        return window_.get_clipboard_text(std::move(complete));
    }

    /// Replaces the clipboard contents with plain text.
    /// @param text Plain text to place on the clipboard, including an empty string.
    /// @param complete Runs when the clipboard accepts the text. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    Operation set_text(std::string text, Completion<void> complete) const {
        return window_.set_clipboard_text(text, std::move(complete));
    }
private:
    friend class Window;
    explicit Clipboard(Window window) : window_(std::move(window)) {}
    Window window_;
};

/// Submit on the UI thread of the open owner. Requests share a FIFO queue per owner. Cancellation, owner closure and application shutdown cancel accepted requests.
class WindowDialogs final {
public:
    /// Opens the owner's file picker.
    /// @param options Settings for this request.
    /// @param complete Receives the selected files, or an empty vector on user dismissal. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_files(FileOpenOptions options, Completion<std::vector<StorageFile>> complete) const;

    /// Opens the owner's folder picker.
    /// @param options Settings for this request.
    /// @param complete Receives the selected folders, or an empty vector on user dismissal. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_folders(FolderOpenOptions options, Completion<std::vector<StorageFolder>> complete) const;

    /// Chooses a save destination. Selecting a file leaves its contents unchanged.
    /// @param options Settings for this request.
    /// @param complete Receives the selected destination, or an empty optional on user dismissal. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation save_file(FileSaveOptions options, Completion<std::optional<StorageFile>> complete) const;

    /// Queues a message on this owner's UI thread. Closing its owner or canceling the request cancels the operation. Clicking Cancel returns the Cancel choice.
    /// @param options Settings for this request.
    /// @param complete Receives the choice made in the dialog. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation show_message(MessageOptions options, Completion<MessageResult> complete) const;
private:
    friend class Window;
    template<class Options, class T> Operation pick(Options options, Completion<T> complete) const;
    explicit WindowDialogs(Window window) : window_(std::move(window)) {}
    Window window_;
};

/// Initial settings copied when an application accepts a window. Sizes are CSS pixels. The owner, if specified, must be open in the same application.
struct WindowOptions {
    /// Resource address of the window's initial document.
    std::string page;

    /// Root model used by bindings in the page.
    ModelPtr data_context;

    /// Caption displayed by the platform.
    std::string title;

    /// Requested client size in CSS pixels.
    Size client_size{960, 640};

    /// Smallest permitted client area in CSS pixels.
    Size min_client_size{};

    /// Window frame and title bar style.
    WindowChrome chrome = WindowChrome::native;

    /// Whether the user can resize the window.
    bool resizable = true;

    /// Presentation requested when the window opens.
    WindowState initial_state = WindowState::normal;

    /// Owning window, or an empty optional for an independent window.
    std::optional<Window> owner;

    /// Local path to a Windows .ico file, or empty to use the application icon.
    std::optional<std::string> icon_path;
};
}
