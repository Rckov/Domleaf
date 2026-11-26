#include <domleaf/application.hpp>
#include <domleaf.h>
#include "dom_internal.hpp"

#include <objbase.h>

#include <charconv>
#include <exception>
#include <limits>
#include <mutex>
#include <new>
#include <system_error>
#include <thread>
#include <unordered_map>
#include <utility>

namespace domleaf {
namespace {

using detail::bytes;
using detail::check;

std::string_view text(DomleafStringView view) {
    if (view.length == 0) {
        return {};
    }
    return {reinterpret_cast<const char*>(view.data), view.length};
}

class Apartment {
public:
    Apartment() {
        auto status = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
        if (FAILED(status)) {
            throw std::system_error(static_cast<int>(status), std::system_category(),
                                    "Domleaf requires a single-threaded COM apartment");
        }
    }
    ~Apartment() { CoUninitialize(); }
    Apartment(const Apartment&) = delete;
    Apartment& operator=(const Apartment&) = delete;
};

std::string component_tag(std::string tag) {
    for (char& character : tag) {
        if (character >= 'A' && character <= 'Z') {
            character = static_cast<char>(character + ('a' - 'A'));
        }
    }
    return tag;
}

std::optional<std::wstring> resource_name(std::string_view uri) {
    constexpr std::string_view prefix = "memory:/";
    if (!uri.starts_with(prefix) || uri.find('\0') != uri.npos) {
        return std::nullopt;
    }
    uri.remove_prefix(prefix.size());
    uri = uri.substr(0, uri.find_first_of("?#"));
    if (uri.empty() || uri.front() == '/' || uri.find('\\') != uri.npos) {
        return std::nullopt;
    }
    std::string path;
    for (std::size_t index = 0; index < uri.size(); ++index) {
        char character = uri[index];
        if (character == '%') {
            if (uri.size() - index < 3) {
                return std::nullopt;
            }
            unsigned decoded = 0;
            const auto start = uri.data() + index + 1;
            const auto result = std::from_chars(start, start + 2, decoded, 16);
            if (result.ec != std::errc{} || result.ptr != start + 2) {
                return std::nullopt;
            }
            character = static_cast<char>(decoded);
            index += 2;
        }
        if (character == '\0') {
            return std::nullopt;
        }
        path.push_back(character);
    }
    if (path.size() > static_cast<std::size_t>((std::numeric_limits<int>::max)())) {
        return std::nullopt;
    }
    const int length = static_cast<int>(path.size());
    const int size = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path.data(), length, nullptr, 0);
    if (size == 0) {
        const DWORD error = GetLastError();
        if (error == ERROR_NO_UNICODE_TRANSLATION) {
            return std::nullopt;
        }
        throw std::system_error(static_cast<int>(error), std::system_category(), "Decode embedded resource URI");
    }
    std::wstring name(size, L'\0');
    if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path.data(), length, name.data(), size) == 0) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Decode embedded resource URI");
    }
    return name;
}

}

std::optional<std::string> load_embedded_resource(std::string_view uri) {
    const auto name = resource_name(uri);
    if (!name) {
        return std::nullopt;
    }
    const HMODULE module = GetModuleHandleW(nullptr);
    if (!module) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Find executable resources");
    }
    const HRSRC resource = FindResourceW(module, name->c_str(), reinterpret_cast<LPCWSTR>(RT_RCDATA));
    if (!resource) {
        const DWORD error = GetLastError();
        if (error == ERROR_RESOURCE_DATA_NOT_FOUND || error == ERROR_RESOURCE_TYPE_NOT_FOUND ||
            error == ERROR_RESOURCE_NAME_NOT_FOUND || error == ERROR_RESOURCE_LANG_NOT_FOUND) {
            return std::nullopt;
        }
        throw std::system_error(static_cast<int>(error), std::system_category(), "Find embedded resource");
    }
    SetLastError(ERROR_SUCCESS);
    const DWORD length = SizeofResource(module, resource);
    if (length == 0) {
        const DWORD error = GetLastError();
        if (error != ERROR_SUCCESS) {
            throw std::system_error(static_cast<int>(error), std::system_category(), "Read embedded resource size");
        }
        return std::string{};
    }
    const HGLOBAL loaded = LoadResource(module, resource);
    if (!loaded) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Load embedded resource");
    }
    const auto* data = static_cast<const char*>(LockResource(loaded));
    if (!data) {
        throw std::system_error(ERROR_RESOURCE_DATA_NOT_FOUND, std::system_category(), "Read embedded resource");
    }
    return std::string(data, length);
}

struct Application::State {
    enum class Loop { ready, running, ended };

    struct Reference {
        ModelPtr model;
        std::size_t count = 1;
    };

    const std::thread::id ui_thread = std::this_thread::get_id();
    Apartment apartment;
    ResourceLoader resources;
    ::Domleaf* engine = nullptr;
    std::unordered_map<std::uint64_t, Reference> models;
    std::unordered_map<const Model*, std::uint64_t> ids;
    std::uint64_t next_id = 0;
    std::uint64_t next_request = 0;
    std::unordered_map<std::uint64_t, std::function<void(Document&)>> dom_requests;
    std::unordered_map<WindowId, std::unordered_map<std::uint64_t, ClipboardHandler>> clipboard_requests;
    std::map<std::string, Component, std::less<>> components;
    std::map<std::string, Converter, std::less<>> converters;
    std::shared_ptr<const ProblemHandler> problem;
    std::shared_ptr<const ClosedHandler> closed;
    std::string output;
    std::string error_text;
    std::string_view callback_error;
    std::exception_ptr failure;
    std::mutex queue_mutex;
    std::vector<std::function<void()>> queue;
    // Changes on the UI thread under queue_mutex. Other threads also read it under the mutex.
    Loop loop = Loop::ready;

    explicit State(ResourceLoader loader) : resources(std::move(loader)) {
        if (!resources) {
            throw std::invalid_argument("An application requires a resource loader.");
        }
        if (domleaf_abi_version() != DOMLEAF_ABI_VERSION) {
            throw Error(DOMLEAF_STATUS_FAILURE, "Incompatible Domleaf DLL ABI version.");
        }
        auto callbacks = table();
        check(domleaf_new(&callbacks, &engine));
    }

    ~State() {
        if (loop == Loop::running || std::this_thread::get_id() != ui_thread ||
            domleaf_free(engine) != DOMLEAF_STATUS_OK) {
            std::terminate();
        }
    }

    void verify_thread() const {
        if (std::this_thread::get_id() != ui_thread) {
            throw Error(DOMLEAF_STATUS_WRONG_THREAD, "This operation requires the Domleaf UI thread.");
        }
    }

    void verify_active() const {
        verify_thread();
        if (loop == Loop::ended) {
            throw std::logic_error("The Domleaf application has ended.");
        }
    }

    std::uint64_t retain(ModelPtr model) {
        if (!model) {
            return 0;
        }
        const Model* key = model.get();
        if (auto existing = ids.find(key); existing != ids.end()) {
            ++models.at(existing->second).count;
            return existing->second;
        }
        const auto id = ++next_id;
        auto entry = models.emplace(id, Reference{std::move(model)}).first;
        try {
            ids.emplace(key, id);
        } catch (...) {
            models.erase(entry);
            throw;
        }
        return id;
    }

    void release(std::uint64_t id) noexcept {
        const auto entry = models.find(id);
        if (entry == models.end()) {
            std::terminate();
        }
        if (--entry->second.count == 0) {
            ids.erase(entry->second.model.get());
            // Let model destruction run after both indices have been updated.
            auto model = std::move(entry->second.model);
            models.erase(entry);
        }
    }

    ModelPtr model(std::uint64_t id) const { return models.at(id).model; }

    Value read(const DomleafValue& value) const {
        switch (value.kind) {
        case DOMLEAF_VALUE_NULL: return {};
        case DOMLEAF_VALUE_BOOL: return value.boolean != 0;
        case DOMLEAF_VALUE_INT: return value.integer;
        case DOMLEAF_VALUE_FLOAT: return value.number;
        case DOMLEAF_VALUE_TEXT: return std::string(text(value.text));
        case DOMLEAF_VALUE_OBJECT: return model(value.object);
        default: throw std::invalid_argument("Unknown Domleaf value kind.");
        }
    }

    DomleafStringView write_text(std::string value) {
        output = std::move(value);
        return bytes(output);
    }

    DomleafValue write(Value value) {
        DomleafValue result{};
        if (auto boolean = std::get_if<bool>(&value)) {
            result.kind = DOMLEAF_VALUE_BOOL;
            result.boolean = *boolean;
        } else if (auto integer = std::get_if<std::int64_t>(&value)) {
            result.kind = DOMLEAF_VALUE_INT;
            result.integer = *integer;
        } else if (auto number = std::get_if<double>(&value)) {
            result.kind = DOMLEAF_VALUE_FLOAT;
            result.number = *number;
        } else if (auto string = std::get_if<std::string>(&value)) {
            result.kind = DOMLEAF_VALUE_TEXT;
            result.text = write_text(std::move(*string));
        } else if (auto object = std::get_if<ModelPtr>(&value); object && *object) {
            result.kind = DOMLEAF_VALUE_OBJECT;
            result.object = retain(std::move(*object));
        }
        return result;
    }

    const Command& command(std::uint64_t id) const {
        const auto* command = dynamic_cast<const Command*>(models.at(id).model.get());
        if (!command) {
            throw std::invalid_argument("The model is not a command.");
        }
        return *command;
    }

    Value make_component(DomleafStringView tag, const DomleafAttribute* input, std::size_t count) {
        const auto factory = components.find(component_tag(std::string(text(tag))));
        if (factory == components.end()) {
            return {};
        }
        Attributes attributes;
        for (std::size_t index = 0; index < count; ++index) {
            attributes.insert_or_assign(component_tag(std::string(text(input[index].name))),
                                        text(input[index].value));
        }
        return factory->second(attributes);
    }

    void run_pending() {
        std::vector<std::function<void()>> pending;
        {
            std::lock_guard lock(queue_mutex);
            pending.swap(queue);
        }
        for (auto& action : pending) {
            action();
        }
    }

    template<class Callback>
    static std::uint8_t call(void* context, Callback callback) noexcept {
        auto& host = *static_cast<State*>(context);
        try {
            callback(host);
            return 1;
        } catch (const std::exception& exception) {
            // Rust copies the message after both callbacks return.
            host.remember_error(exception.what());
        } catch (...) {
            host.callback_error = "The application callback failed.";
        }
        return 0;
    }

    void remember_error(const char* message) noexcept {
        try {
            error_text = message;
            callback_error = error_text;
        } catch (const std::bad_alloc&) {
            callback_error = "Out of memory while reporting the application callback failure.";
        }
    }

    template<class Callback>
    static void dispatch(void* context, Callback callback) noexcept {
        auto& host = *static_cast<State*>(context);
        try {
            if (!host.failure) {
                callback(host);
            }
        } catch (...) {
            host.failure = std::current_exception();
            domleaf_quit(host.engine);
        }
    }

    static void clipboard_complete(void* context, WindowId window, std::uint64_t request,
                                   DomleafStatus status, DomleafStringView value) noexcept {
        dispatch(context, [&](State& host) {
            auto open = host.clipboard_requests.find(window);
            if (open == host.clipboard_requests.end()) {
                return;
            }
            auto pending = open->second.extract(request);
            if (pending.empty()) {
                return;
            }
            auto& complete = pending.mapped();
            if (status != DOMLEAF_STATUS_OK) {
                if (complete) {
                    complete(Error(status, std::string(text(value))));
                } else if (auto handler = host.problem) {
                    (*handler)(text(value));
                }
            } else if (complete) {
                std::optional<std::string> result;
                if (value.data) {
                    result.emplace(text(value));
                }
                complete(std::move(result));
            }
        });
    }

    void clipboard(WindowId window, std::optional<std::string_view> value, ClipboardHandler complete) {
        verify_active();
        auto open = clipboard_requests.find(window);
        if (open == clipboard_requests.end()) {
            throw std::invalid_argument("Clipboard access requires an open window.");
        }
        const auto request = ++next_request;
        auto& pending = open->second;
        pending.emplace(request, std::move(complete));
        const auto status = value
            ? domleaf_clipboard_set_text(engine, window, request, bytes(*value), clipboard_complete)
            : domleaf_clipboard_get_text(engine, window, request, clipboard_complete);
        if (status != DOMLEAF_STATUS_OK) {
            pending.erase(request);
            check(status);
        }
    }

    DomleafHostCallbacks table() noexcept {
        return {
            .user_data = this,
            .get_property = [](void* ctx, auto id, auto name, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.write(h.model(id)->get(text(name))); });
            },
            .set_property = [](void* ctx, auto id, auto name, const auto* value) noexcept {
                return call(ctx, [&](State& h) { h.model(id)->set(text(name), h.read(*value)); });
            },
            .can_execute = [](void* ctx, auto id, const auto* value, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.command(id).can_execute(h.read(*value)); });
            },
            .execute = [](void* ctx, auto id, const auto* value, auto* event, auto* document) noexcept {
                dispatch(ctx, [&](State& h) {
                    if (!event && !document) {
                        h.command(id).execute(h.read(*value));
                    } else if (event && document) {
                        detail::DomAccess access(document);
                        auto data = access.event(*event);
                        h.command(id).execute(h.read(*value), data);
                    } else {
                        throw std::invalid_argument("A DOM event requires its document context.");
                    }
                });
                return std::uint8_t{1};
            },
            .convert = [](void* ctx, auto name, const auto* value, auto* result) noexcept {
                return call(ctx, [&](State& h) {
                    auto converter = h.converters.find(text(name));
                    if (converter == h.converters.end()) {
                        throw std::invalid_argument("Unknown converter: " + std::string(text(name)));
                    }
                    *result = h.write(converter->second(h.read(*value)));
                });
            },
            .list_length = [](void* ctx, auto id, auto* result) noexcept {
                return call(ctx, [&](State& h) {
                    auto length = h.model(id)->size();
                    if (length && *length > static_cast<std::size_t>(std::numeric_limits<std::int64_t>::max())) {
                        throw std::overflow_error("The model collection is too large.");
                    }
                    *result = length ? static_cast<std::int64_t>(*length) : -1;
                });
            },
            .list_item = [](void* ctx, auto id, auto index, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.write(h.model(id)->at(index)); });
            },
            .display = [](void* ctx, auto id, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.write_text(h.model(id)->display()); });
            },
            .equals = [](void* ctx, auto left, auto right, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.model(left)->equals(*h.model(right)); });
            },
            .create_component = [](void* ctx, auto tag, const auto* input, auto count, auto* result) noexcept {
                return call(ctx, [&](State& h) { *result = h.write(h.make_component(tag, input, count)); });
            },
            .retain = [](void* ctx, auto id) noexcept { ++static_cast<State*>(ctx)->models.at(id).count; },
            .release = [](void* ctx, auto id) noexcept { static_cast<State*>(ctx)->release(id); },
            .error_message = [](void* ctx, auto* result) noexcept {
                *result = bytes(static_cast<State*>(ctx)->callback_error);
            },
            .load_resource = [](void* ctx, auto uri, auto* result, auto* found) noexcept {
                return call(ctx, [&](State& h) {
                    auto data = h.resources(text(uri));
                    *found = data.has_value();
                    *result = data ? h.write_text(std::move(*data)) : DomleafStringView{};
                });
            },
            .report = [](void* ctx, auto message) noexcept {
                dispatch(ctx, [&](State& h) {
                    if (auto handler = h.problem) {
                        (*handler)(text(message));
                    }
                });
            },
            .dispatch_posted = [](void* ctx) noexcept {
                dispatch(ctx, [](State& h) { h.run_pending(); });
            },
            .window_closed = [](void* ctx, auto id) noexcept {
                dispatch(ctx, [&](State& h) {
                    h.clipboard_requests.erase(id);
                    if (auto handler = h.closed) {
                        (*handler)(id);
                    }
                });
            },
            .update_dom = [](void* ctx, auto request, auto* document) noexcept {
                dispatch(ctx, [&](State& h) {
                    auto pending = h.dom_requests.extract(request);
                    if (!pending.empty() && document) {
                        detail::DomAccess access(document);
                        auto view = access.document();
                        pending.mapped()(view);
                    }
                });
            },
        };
    }
};

Application::Application(ResourceLoader resources)
    : state_(std::make_unique<State>(std::move(resources))) {}

Application::~Application() = default;

void Application::add_component(std::string tag, Component factory) {
    state_->verify_active();
    if (tag.empty() || !factory ||
        !state_->components.try_emplace(component_tag(std::move(tag)), std::move(factory)).second) {
        throw std::invalid_argument("Expected a new component tag and a component factory.");
    }
}

void Application::add_converter(std::string name, Converter converter) {
    state_->verify_active();
    if (name.empty() || !converter ||
        !state_->converters.try_emplace(std::move(name), std::move(converter)).second) {
        throw std::invalid_argument("Expected a new converter name and a converter.");
    }
}

void Application::on_problem(ProblemHandler handler) {
    state_->verify_thread();
    state_->problem = handler ? std::make_shared<ProblemHandler>(std::move(handler)) : nullptr;
}

void Application::on_window_closed(ClosedHandler handler) {
    state_->verify_thread();
    state_->closed = handler ? std::make_shared<ClosedHandler>(std::move(handler)) : nullptr;
}

WindowId Application::show(std::string_view uri, ModelPtr root, const WindowOptions& options) {
    auto& host = *state_;
    host.verify_active();
    auto html = host.resources(uri);
    if (!html) {
        throw std::runtime_error("Page not found: " + std::string(uri));
    }
    host.verify_active();
    std::string_view markup = *html;
    if (markup.starts_with("\xef\xbb\xbf")) {
        markup.remove_prefix(3);
    }
    const DomleafWindowOptions settings{
        .title = bytes(options.title),
        .width = options.width,
        .height = options.height,
        .min_width = options.min_width,
        .min_height = options.min_height,
        .chrome = options.chrome == WindowChrome::custom ? DOMLEAF_CHROME_CUSTOM : DOMLEAF_CHROME_NATIVE,
        .resizable = options.resizable,
        .maximized = options.maximized,
        .icon_path = bytes(options.icon_path),
    };
    WindowId id{};
    const auto model_id = host.retain(std::move(root));
    const auto status = domleaf_window_open(host.engine, bytes(markup), bytes(uri), model_id, &settings, &id);
    if (status != DOMLEAF_STATUS_OK && model_id != 0) {
        host.release(model_id);
    }
    check(status);
    host.clipboard_requests.try_emplace(id);
    return id;
}

void Application::close(WindowId window) {
    state_->verify_thread();
    check(domleaf_window_close(state_->engine, window));
}

void Application::get_clipboard_text(WindowId window, ClipboardHandler complete) {
    if (!complete) {
        throw std::invalid_argument("A clipboard read requires a completion handler.");
    }
    state_->clipboard(window, std::nullopt, std::move(complete));
}

void Application::set_clipboard_text(WindowId window, std::string_view value, ClipboardHandler complete) {
    state_->clipboard(window, value, std::move(complete));
}

void Application::quit() {
    state_->verify_thread();
    check(domleaf_quit(state_->engine));
}

void Application::update_dom(WindowId window, std::function<void(Document&)> action) {
    auto& host = *state_;
    host.verify_active();
    if (!action) {
        throw std::invalid_argument("A DOM update requires an action.");
    }
    const auto request = ++host.next_request;
    host.dom_requests.emplace(request, std::move(action));
    const auto status = domleaf_window_update_dom(host.engine, window, request);
    if (status != DOMLEAF_STATUS_OK) {
        host.dom_requests.erase(request);
    }
    check(status);
}

void Application::run() {
    auto& host = *state_;
    host.verify_thread();
    {
        std::lock_guard lock(host.queue_mutex);
        if (host.loop != State::Loop::ready) {
            throw std::logic_error("The Domleaf application can run once.");
        }
        host.loop = State::Loop::running;
    }
    const auto status = domleaf_run(host.engine);
    std::vector<std::function<void()>> abandoned;
    {
        std::lock_guard lock(host.queue_mutex);
        host.loop = State::Loop::ended;
        abandoned.swap(host.queue);
    }
    host.dom_requests.clear();
    host.clipboard_requests.clear();
    if (host.failure) {
        std::rethrow_exception(host.failure);
    }
    check(status);
}

void Application::changed(const Model& model, std::string_view property) {
    auto& host = *state_;
    host.verify_thread();
    if (const auto entry = host.ids.find(&model); entry != host.ids.end()) {
        check(domleaf_model_changed(host.engine, entry->second, bytes(property)));
    }
}

bool Application::post(std::function<void()> action) {
    if (!action) {
        throw std::invalid_argument("Posting work requires an action.");
    }
    auto& host = *state_;
    std::unique_lock lock(host.queue_mutex);
    if (host.loop == State::Loop::ended) {
        return false;
    }
    host.queue.push_back(std::move(action));
    const auto status = domleaf_wake(host.engine);
    if (status != DOMLEAF_STATUS_OK) {
        action.swap(host.queue.back());
        host.queue.pop_back();
        lock.unlock();
        check(status);
    }
    return true;
}

}