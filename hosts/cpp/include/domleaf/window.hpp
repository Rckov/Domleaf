#pragma once

#include <domleaf/model.hpp>
#include <domleaf/dialogs.hpp>
#include <domleaf/operation.hpp>
#include <optional>
#include <atomic>
#include <thread>

namespace domleaf {

using WindowId = std::uint64_t;
enum class WindowChrome { native, custom };
enum class WindowState { normal, minimized, maximized };
enum class WindowLifecycle { opening, open, close_pending, closed, failed };
struct Size { double width, height; bool operator==(const Size&) const = default; };
class Application;
class Clipboard;
class WindowDialogs;

class Connection final {
public:
    Connection(const Connection&) = delete;
    Connection& operator=(const Connection&) = delete;
    Connection(Connection&&) noexcept = default;
    Connection& operator=(Connection&&) noexcept = default;
    // Explicit disconnect is UI-affine. Destruction on another thread drops only the slot.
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

// Complete on any thread. Destruction completes an outstanding deferral. Cancel the decision
// on its UI thread before completion. A late completion after force shutdown is harmless.
class CloseDeferral final {
public:
    CloseDeferral(const CloseDeferral&) = delete;
    CloseDeferral& operator=(const CloseDeferral&) = delete;
    CloseDeferral(CloseDeferral&& other) noexcept : decision_(other.decision_.exchange({})) {}
    DOMLEAF_HOST_API ~CloseDeferral();
    DOMLEAF_HOST_API void complete();
    DOMLEAF_HOST_API void cancel_close() const;
private:
    friend class ClosingEventArgs;
    explicit CloseDeferral(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::atomic<std::shared_ptr<detail::CloseDecision>> decision_;
};

class ClosingEventArgs final {
public:
    DOMLEAF_HOST_API void cancel() const;
    DOMLEAF_HOST_API CloseDeferral get_deferral() const;
private:
    friend class Application;
    explicit ClosingEventArgs(std::shared_ptr<detail::CloseDecision> decision) : decision_(std::move(decision)) {}
    std::shared_ptr<detail::CloseDecision> decision_;
};

// Copyable UI-thread handle. The OS window lives independently of its handles.
class Window final {
public:
    DOMLEAF_HOST_API WindowId id() const;
    DOMLEAF_HOST_API Connection on_opened(std::function<void()> handler) const;
    DOMLEAF_HOST_API Connection on_closed(std::function<void()> handler) const;
    DOMLEAF_HOST_API Connection on_closing(std::function<void(ClosingEventArgs&)> handler) const;
    DOMLEAF_HOST_API Connection on_size_changed(std::function<void(Size, Size)> handler) const;
    DOMLEAF_HOST_API Connection on_state_changed(std::function<void(WindowState, WindowState)> handler) const;
    // Any thread. Canceling this wait leaves the window's opening attempt active.
    DOMLEAF_HOST_API Operation wait_for_open(Completion<void> complete) const;
    DOMLEAF_HOST_API WindowLifecycle lifecycle() const;
    DOMLEAF_HOST_API std::optional<Size> client_size() const;
    DOMLEAF_HOST_API std::optional<WindowState> state() const;
    DOMLEAF_HOST_API std::string title() const;
    DOMLEAF_HOST_API void set_title(std::string title) const;
    DOMLEAF_HOST_API void resize(Size size) const;
    DOMLEAF_HOST_API void set_state(WindowState state) const;
    DOMLEAF_HOST_API Operation request_close(Completion<bool> complete) const;
    DOMLEAF_HOST_API WindowDialogs dialogs() const;
    DOMLEAF_HOST_API Clipboard clipboard() const;
    DOMLEAF_HOST_API std::string page() const;
    DOMLEAF_HOST_API ModelPtr data_context() const;
    DOMLEAF_HOST_API std::optional<Window> owner() const;
    // The document and nodes expire on return from action. Completion receives copied
    // results, errors or cancellation on the UI thread.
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

class Clipboard final {
public:
    Operation get_text(Completion<std::optional<std::string>> complete) const {
        return window_.get_clipboard_text(std::move(complete));
    }
    Operation set_text(std::string text, Completion<void> complete) const {
        return window_.set_clipboard_text(text, std::move(complete));
    }
private:
    friend class Window;
    explicit Clipboard(Window window) : window_(std::move(window)) {}
    Window window_;
};

class WindowDialogs final {
public:
    // UI thread, open owner. All dialogs for one owner share a FIFO. User dismissal returns
    // an empty selection. Canceling the operation or closing the owner delivers a cancellation reason.
    DOMLEAF_HOST_API Operation open_files(FileOpenOptions options, Completion<std::vector<StorageFile>> complete) const;
    DOMLEAF_HOST_API Operation open_folders(FolderOpenOptions options, Completion<std::vector<StorageFolder>> complete) const;
    DOMLEAF_HOST_API Operation save_file(FileSaveOptions options, Completion<std::optional<StorageFile>> complete) const;
    // Copies the options and queues an owner-modal message. Result is delivered on the UI thread.
    DOMLEAF_HOST_API Operation show_message(MessageOptions options, Completion<MessageResult> complete) const;
private:
    friend class Window;
    template<class Options, class T> Operation pick(Options options, Completion<T> complete) const;
    explicit WindowDialogs(Window window) : window_(std::move(window)) {}
    Window window_;
};

struct WindowOptions {
    std::string page;
    ModelPtr data_context;
    std::string title;
    // Client dimensions are CSS pixels. Initial snapshots are unavailable until the native window opens.
    Size client_size{960, 640};
    Size min_client_size{};
    WindowChrome chrome = WindowChrome::native;
    bool resizable = true;
    WindowState initial_state = WindowState::normal;
    std::optional<Window> owner;
    // Filesystem location of a Windows .ico file. Leave empty to use the application default.
    std::optional<std::string> icon_path;
};
}
