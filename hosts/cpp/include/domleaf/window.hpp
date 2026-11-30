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

/// Source of the window frame and caption controls.
enum class WindowChrome {
    /// Uses the system frame.
    native,

    /// The page supplies the frame controls.
    custom
};

/// Presentation state of a native window.
enum class WindowState {
    /// Displays the window at its restored size.
    normal,

    /// Minimizes the window.
    minimized,

    /// Expands the window to the available work area.
    maximized
};

/// Stage reached by a window opening or closing request.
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

/// Client-area dimensions in CSS pixels.
struct Size {
    double width, ///< Horizontal extent.

           height; ///< Vertical extent.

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

/// Keeps a close decision pending beyond its event handler.
/// Complete on any thread. Destruction completes an outstanding deferral. Cancel the decision on its UI thread before completion. A late completion after force shutdown is harmless.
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

    /// Completes this deferral once, from any thread.
    DOMLEAF_HOST_API void complete();

    /// Records a veto before completing the deferral.
    DOMLEAF_HOST_API void cancel_close() const;
private:
    friend class ClosingEventArgs;
    explicit CloseDeferral(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::atomic<std::shared_ptr<detail::CloseDecision>> decision_;
};

/// Decision for one window in the current close attempt.
class ClosingEventArgs final {
public:
    /// Vetoes this close attempt on the UI thread.
    DOMLEAF_HOST_API void cancel() const;

    /// Keeps the decision open after the synchronous handler returns.
    /// @return A deferral the caller must complete or destroy.
    DOMLEAF_HOST_API CloseDeferral get_deferral() const;
private:
    friend class Application;
    explicit ClosingEventArgs(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::shared_ptr<detail::CloseDecision> decision_;
};

/// Copyable UI-thread handle to a window. The window remains open when its last handle is destroyed.
class Window final {
public:
    /// Reads the window identifier.
    /// @return The identifier assigned at creation.
    DOMLEAF_HOST_API WindowId id() const;

    /// Subscribes to successful native opening.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_opened(std::function<void()> handler) const;

    /// Subscribes to window closure.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_closed(std::function<void()> handler) const;

    /// Subscribes to close decisions.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_closing(std::function<void(ClosingEventArgs&)> handler) const;

    /// Subscribes to client size changes. The handler receives the previous and current sizes.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_size_changed(std::function<void(Size, Size)> handler) const;

    /// Subscribes to presentation changes. The handler receives the previous and current states.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_state_changed(std::function<void(WindowState, WindowState)> handler) const;

    /// Waits for native opening without blocking the caller.
    /// Any thread. Canceling this wait leaves the window's opening attempt active.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation wait_for_open(Completion<void> complete) const;

    /// Reads the lifecycle snapshot.
    /// @return The last known lifecycle state.
    DOMLEAF_HOST_API WindowLifecycle lifecycle() const;

    /// Reads the current client area.
    /// @return CSS pixel dimensions, or an empty optional before opening.
    DOMLEAF_HOST_API std::optional<Size> client_size() const;

    /// Reads the current native presentation.
    /// @return The state, or an empty optional before opening.
    DOMLEAF_HOST_API std::optional<WindowState> state() const;

    /// Reads the window caption.
    /// @return The title in UTF-8.
    DOMLEAF_HOST_API std::string title() const;

    /// Changes the window caption.
    /// @param title New caption in UTF-8.
    DOMLEAF_HOST_API void set_title(std::string title) const;

    /// Requests a client area size in CSS pixels.
    /// @param size Requested client dimensions in CSS pixels.
    DOMLEAF_HOST_API void resize(Size size) const;

    /// Requests a native presentation state.
    /// @param state Requested presentation of the native window.
    DOMLEAF_HOST_API void set_state(WindowState state) const;

    /// Requests closure of the window and its descendants. Completion reports false on veto.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation request_close(Completion<bool> complete) const;

    /// Accesses dialogs owned by this window.
    /// @return A window-bound dialog service.
    DOMLEAF_HOST_API WindowDialogs dialogs() const;

    /// Accesses the system clipboard for this window.
    /// @return A window-bound clipboard service.
    DOMLEAF_HOST_API Clipboard clipboard() const;

    /// Reads the initial page address.
    /// @return The resource address used at creation.
    DOMLEAF_HOST_API std::string page() const;

    /// Reads the root model.
    /// @return Shared ownership of the root, or an empty pointer for an unbound page.
    DOMLEAF_HOST_API ModelPtr data_context() const;

    /// Looks up the owner.
    /// @return The owning window, or an empty optional for an independent window.
    DOMLEAF_HOST_API std::optional<Window> owner() const;

    /// Queues a document callback on the UI thread.
    /// The document and nodes expire on return from action. Completion receives copied results, errors or cancellation on the UI thread.
    /// @tparam T Successful result type.
    /// @tparam Action Callable type.
    /// @param action Callable to execute.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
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

/// Plain-text clipboard for an open window.
class Clipboard final {
public:
    /// Reads clipboard text. The successful value is empty optional for an absent format, or a string which may be empty.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    Operation get_text(Completion<std::optional<std::string>> complete) const {
        return window_.get_clipboard_text(std::move(complete));
    }

    /// Replaces clipboard text with a copy of the supplied UTF-8 text.
    /// @param text Plain text to place on the clipboard, including an empty string.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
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

/// Queues owner-modal dialogs on the window's UI thread.
class WindowDialogs final {
public:
    /// Requests selection of files.
    /// UI thread, open owner. All dialogs for one owner share a FIFO. User dismissal returns an empty selection. Canceling the operation or closing the owner delivers a cancellation reason.
    /// @param options Settings for this request.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_files(FileOpenOptions options, Completion<std::vector<StorageFile>> complete) const;

    /// Requests selection of folders. User dismissal delivers an empty vector.
    /// @param options Settings for this request.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_folders(FolderOpenOptions options, Completion<std::vector<StorageFolder>> complete) const;

    /// Requests a save destination. Dismissal delivers an empty optional. Selection alone leaves the file untouched.
    /// @param options Settings for this request.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation save_file(FileSaveOptions options, Completion<std::optional<StorageFile>> complete) const;

    /// Requests a message dialog with the specified choices.
    /// Copies the options and queues an owner-modal message. Result is delivered on the UI thread.
    /// @param options Settings for this request.
    /// @param complete Receives the result, cancellation reason or error of the accepted request.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation show_message(MessageOptions options, Completion<MessageResult> complete) const;
private:
    friend class Window;
    template<class Options, class T> Operation pick(Options options, Completion<T> complete) const;
    explicit WindowDialogs(Window window) : window_(std::move(window)) {}
    Window window_;
};

/// Initial settings copied when the application accepts a window.
struct WindowOptions {
    /// Resource address of the page.
    std::string page;

    /// Root model used by page bindings.
    ModelPtr data_context;

    /// Initial window caption.
    std::string title;

    /// Requested client size in CSS pixels.
    Size client_size{960, 640};

    /// Minimum client size in CSS pixels.
    Size min_client_size{};

    /// Source of the window frame.
    WindowChrome chrome = WindowChrome::native;

    /// Whether the user can resize the window.
    bool resizable = true;

    /// Native presentation requested at opening.
    WindowState initial_state = WindowState::normal;

    /// Owning window, or an empty optional for an independent window.
    std::optional<Window> owner;

    /// Local path to a Windows .ico file, or empty to use the application icon.
    std::optional<std::string> icon_path;
};
}
