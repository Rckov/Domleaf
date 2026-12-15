#include <domleaf/application.hpp>
#include <domleaf/observable_model.hpp>
#include <domleaf.h>
#include "dom_internal.hpp"

#include "platform/bootstrap.hpp"

#include <exception>
#include <deque>
#include <cstdio>
#include <limits>
#include <mutex>
#include <new>
#include <thread>
#include <unordered_map>
#include <utility>

namespace domleaf {
struct detail::OperationOwner {
    std::mutex mutex;
    ::Domleaf* engine = nullptr;
};

void Operation::cancel() const {
    if (io_) {
        domleaf_stream_operation_cancel(static_cast<const DomleafStreamOperation*>(io_.get()));
        return;
    }
    if (auto owner = owner_.lock()) {
        std::lock_guard lock(owner->mutex);
        if (owner->engine) detail::check(domleaf_operation_cancel(owner->engine, id_));
    }
}

namespace {

using detail::bytes;
using detail::check;

std::string_view text(DomleafStringView view) {
    if (view.length == 0) {
        return {};
    }
    return {reinterpret_cast<const char*>(view.data), view.length};
}

std::string component_tag(std::string tag) {
    for (char& character : tag) {
        if (character >= 'A' && character <= 'Z') {
            character = static_cast<char>(character + ('a' - 'A'));
        }
    }
    return tag;
}

}

namespace {
template<class... Args>
struct WindowSignal {
    using Slot = std::function<void(Args...)>;
    std::vector<std::weak_ptr<Slot>> slots;
    std::shared_ptr<Slot> add(Slot handler) {
        if (!handler) throw Error(ErrorCode::invalid_argument, "Missing window event handler.");
        std::erase_if(slots, [](const auto& slot) { return slot.expired(); });
        auto slot = std::make_shared<Slot>(std::move(handler));
        slots.push_back(slot);
        return slot;
    }
    void fire(Args... args) {
        auto snapshot = slots;
        for (const auto& weak : snapshot) if (auto slot = weak.lock()) (*slot)(args...);
    }
};
}

struct detail::CloseDecision {
    std::thread::id thread = std::this_thread::get_id();
    std::weak_ptr<OperationOwner> runtime;
    Application* app;
    WindowId window;
    uint64_t ticket;
    size_t deferrals = 0;
    bool dispatching = true, active = true, veto = false;
    void verify() const {
        if (std::this_thread::get_id() != thread) throw Error(ErrorCode::wrong_thread, "Closing decision needs the UI thread.");
        if (!active || runtime.expired()) throw Error(ErrorCode::invalid_state, "Closing decision has ended.");
    }
    void finish() {
        if (dispatching || deferrals || !active) return;
        active = false;
        if (auto owner = runtime.lock(); owner && owner->engine) {
            const auto status = domleaf_window_vote(owner->engine, window, ticket, !veto);
            if (status != DOMLEAF_STATUS_INVALID_STATE) detail::check(status);
        }
    }
};

void ClosingEventArgs::cancel() const { decision_->verify(); decision_->veto = true; }
CloseDeferral ClosingEventArgs::get_deferral() const {
    decision_->verify();
    if (!decision_->dispatching) throw Error(ErrorCode::invalid_state, "Closing handler has returned.");
    ++decision_->deferrals;
    return CloseDeferral(decision_);
}
CloseDeferral::~CloseDeferral() { complete(); }
void CloseDeferral::cancel_close() const {
    auto decision = decision_.load();
    if (!decision) throw Error(ErrorCode::invalid_state, "Deferral has completed.");
    decision->verify();
    decision->veto = true;
}
void CloseDeferral::complete() {
    auto decision = decision_.exchange({});
    if (!decision) return;
    auto release = [decision] {
        if (!decision->active) return;
        --decision->deferrals;
        decision->finish();
    };
    if (std::this_thread::get_id() == decision->thread) { release(); return; }
    if (auto owner = decision->runtime.lock()) {
        std::lock_guard lock(owner->mutex);
        if (owner->engine) decision->app->dispatcher().post(std::move(release));
    }
}

struct Window::Data {
    Application* app;
    std::weak_ptr<detail::OperationOwner> runtime;
    std::thread::id thread;
    WindowId id{};
    std::string title, page;
    ModelPtr model;
    std::optional<Window> owner;
    WindowLifecycle lifecycle = WindowLifecycle::opening;
    std::optional<Size> size;
    std::optional<WindowState> state;
    bool ever_opened = false;
    std::shared_ptr<detail::CloseDecision> decision;
    WindowSignal<> opened, closed;
    WindowSignal<ClosingEventArgs&> closing;
    WindowSignal<Size, Size> resized;
    WindowSignal<WindowState, WindowState> state_changed;
};

struct Application::State {
    enum class Loop { ready, running, ended };

    struct Reference {
        ModelPtr model;
        std::size_t count = 1;
    };

    const std::thread::id ui_thread = std::this_thread::get_id();
    detail::PlatformBootstrap bootstrap;
    ResourceLoader resources;
    ::Domleaf* engine = nullptr;
    std::shared_ptr<detail::OperationOwner> operation_owner = std::make_shared<detail::OperationOwner>();
    std::unordered_map<std::uint64_t, Reference> models;
    std::unordered_map<const Model*, std::uint64_t> ids;
    std::uint64_t next_id = 0;
    std::map<std::string, Component, std::less<>> components;
    std::map<std::string, Converter, std::less<>> converters;
    WindowSignal<const Diagnostic&> diagnostics;
    WindowSignal<const PlatformPreferencesSnapshot&> preference_changes;
    bool watching_preferences = false;
    std::map<WindowId, std::shared_ptr<Window::Data>> windows;
    std::string output;
    std::string error_text;
    std::string_view callback_error;
    std::exception_ptr failure;
    std::mutex queue_mutex;
    std::deque<std::function<void()>> queue;
    // Changes on the UI thread under queue_mutex. Other threads also read it under the mutex.
    Loop loop = Loop::ready;
    bool stopping = false;

    explicit State(ResourceLoader loader) : resources(std::move(loader)) {
        if (!resources) {
            throw Error(ErrorCode::invalid_argument, "An application requires a resource loader.");
        }
        const auto version = domleaf_abi_version();
        if (version != DOMLEAF_ABI_VERSION) {
            throw Error(ErrorCode::abi_mismatch, "Native ABI version " + std::to_string(version) +
                " is incompatible with required version " + std::to_string(DOMLEAF_ABI_VERSION) + ".");
        }
        auto callbacks = table();
        check(domleaf_new(&callbacks, &engine));
        operation_owner->engine = engine;
    }

    ~State() {
        if (loop == Loop::running || std::this_thread::get_id() != ui_thread) {
            std::terminate();
        }
        {
            std::lock_guard lock(operation_owner->mutex);
            operation_owner->engine = nullptr;
        }
        stopping = true;
        if (domleaf_free(engine) != DOMLEAF_STATUS_OK) std::terminate();
    }

    void verify_thread() const {
        if (std::this_thread::get_id() != ui_thread) {
            throw Error(ErrorCode::wrong_thread, "This operation requires the Domleaf UI thread.");
        }
    }

    void verify_active() const {
        verify_thread();
        if (stopping || loop == Loop::ended) {
            throw Error(ErrorCode::invalid_state, "The Domleaf application has ended.");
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
        default: throw Error(ErrorCode::invalid_argument, "Unknown Domleaf value kind.");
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
            throw Error(ErrorCode::invalid_argument, "The model is not a command.");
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
        std::function<void()> action;
        {
            std::lock_guard lock(queue_mutex);
            if (queue.empty()) return;
            action = std::move(queue.front());
            queue.pop_front();
        }
        action();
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
            if (!host.failure) host.failure = std::current_exception();
            std::lock_guard lock(host.queue_mutex);
            if (!host.stopping) {
                host.stopping = true;
                domleaf_quit(host.engine);
            }
        }
    }

    template<class T, class Read, class Submit>
    Operation submit(Completion<T> complete, Read read, Submit submit_native) {
        if (!complete) throw Error(ErrorCode::invalid_argument, "Missing operation callback.");
        struct Context {
            State& host;
            Completion<T> complete;
            Read read;
        };
        auto context = std::make_unique<Context>(Context{*this, std::move(complete), std::move(read)});
        DomleafCompletion callbacks{
            context.get(),
            [](void* pointer, std::uint64_t, const DomleafOperationResult* result) noexcept {
                auto& request = *static_cast<Context*>(pointer);
                try {
                    if (result->outcome == DOMLEAF_OPERATION_SUCCEEDED) {
                        if constexpr (std::is_invocable_v<Read&, const void*, Completion<T>&>) {
                            request.read(result->value, request.complete);
                        } else {
                            request.complete(request.read(result->value));
                        }
                    } else if (result->outcome == DOMLEAF_OPERATION_CANCELED) {
                        request.complete(static_cast<CancellationReason>(result->reason));
                    } else {
                        request.complete(Error(static_cast<ErrorCode>(result->error), std::string(text(result->message)),
                            result->has_native_error ? std::optional(result->native_error) : std::nullopt));
                    }
                } catch (...) {
                    auto& host = request.host;
                    if (!host.failure) host.failure = std::current_exception();
                    std::lock_guard lock(host.queue_mutex);
                    if (!host.stopping) {
                        host.stopping = true;
                        domleaf_quit(host.engine);
                    }
                }
            },
            [](void* pointer) noexcept { delete static_cast<Context*>(pointer); }
        };
        std::uint64_t id = 0;
        check(submit_native(engine, callbacks, &id));
        context.release();
        return Operation(std::weak_ptr(operation_owner), id);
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
                        throw Error(ErrorCode::invalid_argument, "A DOM event requires its document context.");
                    }
                });
                return std::uint8_t{1};
            },
            .convert = [](void* ctx, auto name, const auto* value, auto* result) noexcept {
                return call(ctx, [&](State& h) {
                    auto converter = h.converters.find(text(name));
                    if (converter == h.converters.end()) {
                        throw Error(ErrorCode::invalid_argument, "Unknown converter: " + std::string(text(name)));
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
            .report = [](void* ctx, const DomleafDiagnostic* data) noexcept {
                dispatch(ctx, [&](State& h) {
                    auto optional = [](DomleafStringView v) -> std::optional<std::string> {
                        if (!v.length) return std::nullopt;
                        return std::string(text(v));
                    };
                    Diagnostic d{};
                    d.code = static_cast<DiagnosticCode>(data->code);
                    d.severity = static_cast<DiagnosticSeverity>(data->severity);
                    d.message = text(data->message);
                    if (data->window_id) d.window_id = data->window_id;
                    if (data->operation_id) d.operation_id = data->operation_id;
                    if (data->has_native_error) d.native_error_code = data->native_error_code;
                    d.resource_uri = optional(data->resource_uri);
                    d.component_uri = optional(data->component_uri);
                    d.binding_expression = optional(data->binding_expression);
                    d.property_path = optional(data->property_path);
                    h.diagnostics.fire(d);
                });
            },
            .dispatch_posted = [](void* ctx) noexcept {
                dispatch(ctx, [](State& h) { h.run_pending(); });
            },
            .window_event = [](void* ctx, auto id, uint32_t kind, DomleafStringView, double width, double height, uint32_t state, uint64_t ticket) noexcept {
                dispatch(ctx, [&](State& h) {
                    const auto record = h.windows.at(id);
                    if (kind == DOMLEAF_WINDOW_CLOSING) {
                        auto decision = std::make_shared<detail::CloseDecision>();
                        decision->runtime = record->runtime;
                        decision->app = record->app;
                        decision->window = id;
                        decision->ticket = ticket;
                        record->decision = decision;
                        ClosingEventArgs args(decision);
                        record->closing.fire(args);
                        decision->dispatching = false;
                        decision->finish();
                        return;
                    }
                    if (kind == DOMLEAF_WINDOW_CLOSE_PENDING) { record->lifecycle = WindowLifecycle::close_pending; return; }
                    if (kind == DOMLEAF_WINDOW_CLOSE_VETOED) { record->lifecycle = WindowLifecycle::open; return; }
                    if (kind == DOMLEAF_WINDOW_OPENED || kind == DOMLEAF_WINDOW_SNAPSHOT) {
                        if (kind == DOMLEAF_WINDOW_OPENED) record->lifecycle = WindowLifecycle::open;
                        auto previous_size = record->size;
                        auto previous_state = record->state;
                        record->size = Size{width, height};
                        record->state = static_cast<WindowState>(state);
                        if (kind == DOMLEAF_WINDOW_OPENED) { record->ever_opened = true; record->opened.fire(); }
                        if (previous_size && *previous_size != *record->size) record->resized.fire(*previous_size, *record->size);
                        if (previous_state && *previous_state != *record->state) record->state_changed.fire(*previous_state, *record->state);
                    } else {
                        record->lifecycle = kind == DOMLEAF_WINDOW_FAILED ? WindowLifecycle::failed : WindowLifecycle::closed;
                        h.windows.erase(id);
                        if (kind == DOMLEAF_WINDOW_CLOSED && record->ever_opened) record->closed.fire();
                    }
                });
            },
        };
    }
};

Application::Application(ResourceLoader resources)
    : state_(std::make_unique<State>(std::move(resources))), dispatcher_(*this) {}

Application::~Application() = default;
detail::ModelRuntime::ModelRuntime(Application& app)
    : app_(&app), owner_(app.state_->operation_owner), thread_(app.state_->ui_thread) { active(); }
Application& detail::ModelRuntime::active() const {
    if (thread_ != std::this_thread::get_id()) throw Error(ErrorCode::wrong_thread, "Model access requires the UI thread.");
    if (auto owner = owner_.lock(); !owner || !owner->engine)
        throw Error(ErrorCode::disposed, "Model application was destroyed.");
    app_->state_->verify_active();
    return *app_;
}

Operation Application::get_capabilities(Completion<PlatformCapabilities> complete) {
    state_->verify_active();
    return state_->submit<PlatformCapabilities>(std::move(complete), [](const void* payload) {
        const auto& value = *static_cast<const DomleafCapabilities*>(payload);
        return PlatformCapabilities(value.available, value.can_disable_overwrite_confirmation != 0);
    }, domleaf_get_capabilities);
}

void Application::add_component(std::string tag, Component factory) {
    state_->verify_active();
    if (tag.empty() || !factory ||
        !state_->components.try_emplace(component_tag(std::move(tag)), std::move(factory)).second) {
        throw Error(ErrorCode::invalid_argument, "Expected a new component tag and a component factory.");
    }
}

void Application::add_converter(std::string name, Converter converter) {
    state_->verify_active();
    if (name.empty() || !converter ||
        !state_->converters.try_emplace(std::move(name), std::move(converter)).second) {
        throw Error(ErrorCode::invalid_argument, "Expected a new converter name and a converter.");
    }
}

Connection Application::on_diagnostic(DiagnosticHandler handler) {
    state_->verify_active();
    return Connection(state_->diagnostics.add(std::move(handler)));
}

Window Application::open_window(WindowOptions options) {
    auto& host = *state_;
    host.verify_active();
    if (options.page.empty()) throw Error(ErrorCode::invalid_argument, "A window needs a page.");
    if (options.owner && (&options.owner->application() != this || options.owner->lifecycle() != WindowLifecycle::open))
        throw Error(ErrorCode::invalid_state, "The owner must be open in this application.");
    if (options.chrome != WindowChrome::native && options.chrome != WindowChrome::custom)
        throw Error(ErrorCode::invalid_argument, "Unknown window chrome.");
    if (options.initial_state != WindowState::normal && options.initial_state != WindowState::minimized && options.initial_state != WindowState::maximized)
        throw Error(ErrorCode::invalid_argument, "Unknown initial window state.");
    auto record = std::make_shared<Window::Data>();
    record->app = this;
    record->runtime = host.operation_owner;
    record->thread = host.ui_thread;
    record->title = options.title;
    record->page = options.page;
    record->model = options.data_context;
    record->owner = options.owner;
    decltype(host.windows) allocating;
    auto entry = allocating.extract(allocating.emplace(0, record).first);
    const DomleafWindowOptions settings{
        .title = bytes(options.title),
        .width = options.client_size.width,
        .height = options.client_size.height,
        .min_width = options.min_client_size.width,
        .min_height = options.min_client_size.height,
        .chrome = options.chrome == WindowChrome::custom ? DOMLEAF_CHROME_CUSTOM : DOMLEAF_CHROME_NATIVE,
        .resizable = options.resizable,
        .initial_state = static_cast<uint8_t>(options.initial_state),
        .owner = options.owner ? options.owner->id() : 0,
        .icon_path = options.icon_path ? bytes(*options.icon_path) : DomleafStringView{},
    };
    WindowId id{};
    const auto model_id = host.retain(std::move(options.data_context));
    const auto status = domleaf_window_open(host.engine, bytes(options.page), model_id, &settings, &id);
    if (status != DOMLEAF_STATUS_OK && model_id != 0) {
        host.release(model_id);
    }
    check(status);
    record->id = id;
    entry.key() = id;
    host.windows.insert(std::move(entry));
    return Window(std::move(record));
}

Application& Window::application() const {
    if (data_->thread != std::this_thread::get_id()) throw Error(ErrorCode::wrong_thread, "Window requires its UI thread.");
    if (auto owner = data_->runtime.lock(); !owner || !owner->engine)
        throw Error(ErrorCode::disposed, "The window's application was destroyed.");
    return *data_->app;
}

Connection Window::on_opened(std::function<void()> handler) const {
    application().state_->verify_active();
    return Connection(data_->opened.add(std::move(handler)));
}
Connection Window::on_closed(std::function<void()> handler) const {
    application().state_->verify_active();
    return Connection(data_->closed.add(std::move(handler)));
}
Connection Window::on_closing(std::function<void(ClosingEventArgs&)> handler) const {
    application().state_->verify_active();
    return Connection(data_->closing.add(std::move(handler)));
}
Connection Window::on_size_changed(std::function<void(Size, Size)> handler) const {
    application().state_->verify_active();
    return Connection(data_->resized.add(std::move(handler)));
}
Connection Window::on_state_changed(std::function<void(WindowState, WindowState)> handler) const {
    application().state_->verify_active();
    return Connection(data_->state_changed.add(std::move(handler)));
}

Operation Window::wait_for_open(Completion<void> complete) const {
    // Rejected callbacks may cancel other operations from their destructors.
    // Destroy the last reference after releasing both the lock and runtime.
    auto callback = std::make_shared<Completion<void>>(std::move(complete));
    auto runtime = data_->runtime.lock();
    if (!runtime) throw Error(ErrorCode::disposed, "Window application was destroyed.");
    std::lock_guard lock(runtime->mutex);
    if (!runtime->engine) throw Error(ErrorCode::disposed, "Window application was destroyed.");
    if (!*callback) throw Error(ErrorCode::invalid_argument, "Missing operation callback.");
    return data_->app->state_->submit<void>(
        [callback](Result<void> result) { (*callback)(std::move(result)); },
        [](const void*) { return std::monostate{}; },
        [&](auto* engine, auto callbacks, auto* id) { return domleaf_window_wait_open(engine, data_->id, callbacks, id); });
}
std::optional<Window> Window::owner() const { application(); return data_->owner; }
std::string Window::page() const { application(); return data_->page; }
ModelPtr Window::data_context() const { application(); return data_->model; }
WindowDialogs Window::dialogs() const { application(); return WindowDialogs(*this); }
Operation WindowDialogs::show_message(MessageOptions options, Completion<MessageResult> complete) const {
    auto& host = *window_.application().state_;
    host.verify_active();
    return host.submit<MessageResult>(std::move(complete), [](const void* p) { return static_cast<MessageResult>(*static_cast<const uint32_t*>(p)); },
        [&](auto* engine, auto callbacks, auto* id) {
            DomleafMessageOptions input{bytes(options.title), bytes(options.text), static_cast<uint32_t>(options.buttons),
                options.default_button ? static_cast<uint32_t>(*options.default_button) : 0};
            return domleaf_show_message(engine, window_.id(), &input, callbacks, id);
        });
}
struct StorageItem::Data {
    Application* app;
    std::weak_ptr<detail::OperationOwner> owner;
    std::thread::id thread;
    std::shared_ptr<const DomleafStorageItem> item;
    DomleafStorageItemInfo info{};
    Data(Application& application, std::weak_ptr<detail::OperationOwner> runtime, const DomleafStorageItem* borrowed)
        : app(&application), owner(std::move(runtime)), thread(std::this_thread::get_id()) {
        domleaf_storage_item_retain(borrowed);
        item = {borrowed, domleaf_storage_item_release};
        check(domleaf_storage_item_info(borrowed, &info));
    }
};
namespace {
const DomleafStream* native_stream(const std::shared_ptr<const void>& handle) {
    if (!handle) throw Error(ErrorCode::disposed, "Stream is closed or moved.");
    return static_cast<const DomleafStream*>(handle.get());
}
template<class T, class Decode, class Submit>
void submit_stream(Completion<T> complete, Decode decode, Submit submit) {
    if (!complete) throw Error(ErrorCode::invalid_argument, "Missing stream callback.");
    struct Context { Completion<T> complete; Decode decode; };
    auto context = std::make_unique<Context>(Context{std::move(complete), std::move(decode)});
    DomleafCompletion callbacks{context.get(),
        [](void* p, std::uint64_t, const DomleafOperationResult* value) noexcept {
            auto& ctx = *static_cast<Context*>(p);
            try {
                Result<T> result = [&]() -> Result<T> {
                    if (value->outcome == DOMLEAF_OPERATION_CANCELED) return static_cast<CancellationReason>(value->reason);
                    if (value->outcome == DOMLEAF_OPERATION_SUCCEEDED)
                        return detail::invocation_result([&] { return ctx.decode(value->value); });
                    return Error(static_cast<ErrorCode>(value->error), std::string(text(value->message)),
                        value->has_native_error ? std::optional(value->native_error) : std::nullopt);
                }();
                ctx.complete(std::move(result));
            } catch (const std::exception& error) {
                std::fprintf(stderr, "Domleaf stream completion: %s\n", error.what());
            } catch (...) {
                std::fputs("Domleaf stream completion threw an unknown exception.\n", stderr);
            }
        }, [](void* p) noexcept { delete static_cast<Context*>(p); }};
    check(submit(callbacks));
    context.release();
}
template<class T, class Decode>
std::shared_ptr<const DomleafStreamOperation> submit_io(const DomleafStream* stream, std::uint32_t kind,
    const std::uint8_t* bytes, size_t length, Completion<T> complete, Decode decode) {
    const DomleafStreamOperation* op{};
    submit_stream<T>(std::move(complete), std::move(decode), [&](DomleafCompletion callbacks) {
        return domleaf_stream_submit(stream, kind, bytes, length, callbacks, &op);
    });
    return {op, domleaf_stream_operation_release};
}
}
Stream::Stream(const void* value) {
    auto* stream = static_cast<const DomleafStream*>(value);
    domleaf_stream_retain(stream);
    handle_ = std::shared_ptr<const DomleafStream>(stream, domleaf_stream_release);
}
size_t Stream::read(std::span<std::uint8_t> destination) const {
    size_t count{};
    check(domleaf_stream_io(native_stream(handle_.load()), DOMLEAF_STREAM_READ, destination.data(), destination.size(), &count));
    return count;
}
void Stream::write(std::span<const std::uint8_t> data) const {
    size_t count{};
    check(domleaf_stream_io(native_stream(handle_.load()), DOMLEAF_STREAM_WRITE, const_cast<std::uint8_t*>(data.data()), data.size(), &count));
}
void Stream::flush() const {
    size_t count{};
    check(domleaf_stream_io(native_stream(handle_.load()), DOMLEAF_STREAM_FLUSH, nullptr, 0, &count));
}
void Stream::close() const {
    if (auto stream = handle_.exchange({})) check(domleaf_stream_close(native_stream(stream), nullptr));
}
void Stream::close_async(Completion<void> complete) const {
    submit_stream<void>(std::move(complete), [](const void*) { return std::monostate{}; },
        [this](const DomleafCompletion& callbacks) {
            auto stream = handle_.exchange({});
            return domleaf_stream_close(native_stream(stream), &callbacks);
        });
}
Operation Stream::read_async(size_t count, Completion<std::vector<std::uint8_t>> complete) const {
    auto op = submit_io<std::vector<std::uint8_t>>(native_stream(handle_.load()), DOMLEAF_STREAM_READ, nullptr, count,
        std::move(complete), [](const void* data) {
            const auto& view = *static_cast<const DomleafStringView*>(data);
            if (!view.length) return std::vector<std::uint8_t>{};
            return std::vector<std::uint8_t>(view.data, view.data + view.length);
        });
    return Operation(op, domleaf_stream_operation_id(op.get()));
}
Operation Stream::write_async(std::span<const std::uint8_t> data, Completion<void> complete) const {
    auto op = submit_io<void>(native_stream(handle_.load()), DOMLEAF_STREAM_WRITE, data.data(), data.size(),
        std::move(complete), [](const void*) { return std::monostate{}; });
    return Operation(op, domleaf_stream_operation_id(op.get()));
}
Operation Stream::flush_async(Completion<void> complete) const {
    auto op = submit_io<void>(native_stream(handle_.load()), DOMLEAF_STREAM_FLUSH, nullptr, 0,
        std::move(complete), [](const void*) { return std::monostate{}; });
    return Operation(op, domleaf_stream_operation_id(op.get()));
}
std::string StorageItem::name() const { return std::string(text(data_->info.name)); }
namespace {
PlatformPreferencesSnapshot appearance(DomleafPreferences value) {
    return {static_cast<PlatformTheme>(value.theme), value.motion == 0 ? std::nullopt : std::optional(value.motion == 2)};
}
}
PlatformPreferencesSnapshot PlatformPreferences::current() const {
    auto& host = *app_.state_;
    host.verify_active();
    DomleafPreferences value{};
    check(domleaf_preferences_current(host.engine, &value));
    return appearance(value);
}
Connection PlatformPreferences::on_changed(std::function<void(const PlatformPreferencesSnapshot&)> handler) const {
    auto& host = *app_.state_;
    host.verify_active();
    auto slot = host.preference_changes.add(std::move(handler));
    if (!host.watching_preferences) {
        check(domleaf_preferences_listen(host.engine, &host, [](void* p, DomleafPreferences value) noexcept {
            Application::State::dispatch(p, [&](auto& state) { state.preference_changes.fire(appearance(value)); });
        }));
        host.watching_preferences = true;
    }
    return Connection(std::move(slot));
}
Operation DesktopIntegration::open_uri(std::string uri, Completion<void> complete) const {
    auto& host = *app_.state_;
    host.verify_active();
    return host.submit<void>(std::move(complete), [](const void*) { return std::monostate{}; },
        [&](auto* engine, auto callbacks, auto* id) { return domleaf_desktop_open_uri(engine, bytes(uri), callbacks, id); });
}
Operation DesktopIntegration::open_item(StorageItem item, Completion<void> complete) const {
    auto& host = *app_.state_;
    host.verify_active();
    return host.submit<void>(std::move(complete), [](const void*) { return std::monostate{}; },
        [&](auto* engine, auto callbacks, auto* id) { return domleaf_desktop_open_item(engine, item.data_->item.get(), callbacks, id); });
}
Operation DesktopIntegration::reveal(StorageItem item, Completion<RevealResult> complete) const {
    auto& host = *app_.state_;
    host.verify_active();
    return host.submit<RevealResult>(std::move(complete), [](const void* p) { return static_cast<RevealResult>(*static_cast<const uint32_t*>(p)); },
        [&](auto* engine, auto callbacks, auto* id) { return domleaf_desktop_reveal(engine, item.data_->item.get(), callbacks, id); });
}
std::string StorageItem::uri() const { return std::string(text(data_->info.uri)); }
std::optional<std::string> StorageItem::local_path() const {
    if (!data_->info.local_path.length) return {};
    return std::string(text(data_->info.local_path));
}
Operation StorageFile::open(std::optional<StorageWriteMode> write, Completion<Stream> complete) const {
    const auto owner = data_->owner.lock();
    if (!owner) throw Error(ErrorCode::disposed, "Application disposed.");
    if (data_->thread != std::this_thread::get_id()) throw Error(ErrorCode::wrong_thread, "Open requires the application thread.");
    if (!owner->engine) throw Error(ErrorCode::disposed, "Application disposed.");
    auto& host = *data_->app->state_;
    host.verify_active();
    const auto mode = write ? static_cast<std::uint32_t>(*write) : 0;
    if (write && (mode < 1 || mode > 3)) throw Error(ErrorCode::invalid_argument, "Invalid storage write mode.");
    return host.submit<Stream>(std::move(complete), [](const void* p) { return Stream(p); },
        [&](auto* engine, auto callbacks, auto* id) { return domleaf_storage_open(engine, data_->item.get(), mode, callbacks, id); });
}
Operation StorageFile::open_read(Completion<Stream> complete) const { return open(std::nullopt, std::move(complete)); }
Operation StorageFile::open_write(StorageWriteMode mode, Completion<Stream> complete) const {
    return open(mode, std::move(complete));
}

template<class Options, class T>
Operation WindowDialogs::pick(Options options, Completion<T> complete) const {
    auto& app = window_.application();
    auto& host = *app.state_;
    host.verify_active();
    constexpr bool folder = std::is_same_v<Options, FolderOpenOptions>;
    constexpr bool save = std::is_same_v<Options, FileSaveOptions>;
    auto kind = DOMLEAF_PICK_FILE;
    if constexpr (folder) kind = DOMLEAF_PICK_FOLDER;
    if constexpr (save) kind = DOMLEAF_PICK_SAVE;
    auto input = domleaf_picker_options_init(kind);
    input.title = bytes(options.title);
    if (options.suggested_start_folder) input.folder = options.suggested_start_folder->data_->item.get();
    if constexpr (save) {
        input.filename = bytes(options.suggested_file_name);
        input.extension = bytes(options.default_extension);
        input.overwrite = options.confirm_overwrite;
    } else input.multiple = options.allow_multiple;
    std::vector<DomleafFileFilter> filters;
    std::vector<std::vector<DomleafStringView>> views;
    if constexpr (!folder) {
        const auto& entries = [&]() -> const auto& {
            if constexpr (save) return options.file_type_choices;
            else return options.file_type_filters;
        }();
        for (auto& entry : entries) {
            auto& extensions = views.emplace_back();
            for (auto& value : entry.extensions) extensions.push_back(bytes(value));
            auto ext = extensions.data();
            auto& mime = views.emplace_back();
            for (auto& value : entry.mime_types) mime.push_back(bytes(value));
            filters.push_back({bytes(entry.display_name), ext, entry.extensions.size(), mime.data(), mime.size()});
        }
        input.filters = filters.data();
        input.filter_count = filters.size();
    }
    return host.submit<T>(std::move(complete), [&app, owner = host.operation_owner](const void* p) {
        const auto& items = *static_cast<const DomleafStorageItems*>(p);
        T result;
        for (size_t i = 0; i < items.length; ++i) {
            auto data = std::make_shared<StorageItem::Data>(app, owner, items.data[i]);
            if constexpr (save) result = StorageFile(std::move(data));
            else if constexpr (folder) result.push_back(StorageFolder(std::move(data)));
            else result.push_back(StorageFile(std::move(data)));
        }
        return result;
    }, [&](auto* engine, auto callbacks, auto* id) { return domleaf_pick(engine, window_.id(), &input, callbacks, id); });
}
Operation WindowDialogs::open_files(FileOpenOptions options, Completion<std::vector<StorageFile>> complete) const {
    return pick<FileOpenOptions, std::vector<StorageFile>>(std::move(options), std::move(complete));
}
Operation WindowDialogs::open_folders(FolderOpenOptions options, Completion<std::vector<StorageFolder>> complete) const {
    return pick<FolderOpenOptions, std::vector<StorageFolder>>(std::move(options), std::move(complete));
}
Operation WindowDialogs::save_file(FileSaveOptions options, Completion<std::optional<StorageFile>> complete) const {
    return pick<FileSaveOptions, std::optional<StorageFile>>(std::move(options), std::move(complete));
}
Clipboard Window::clipboard() const { application(); return Clipboard(*this); }
WindowId Window::id() const { application(); return data_->id; }
WindowLifecycle Window::lifecycle() const { application(); return data_->lifecycle; }
std::optional<Size> Window::client_size() const { application(); return data_->size; }
std::optional<WindowState> Window::state() const { application(); return data_->state; }
std::string Window::title() const { application(); return data_->title; }
void Window::set_title(std::string title) const {
    auto& host = *application().state_;
    host.verify_active();
    check(domleaf_window_set_title(host.engine, data_->id, bytes(title)));
    data_->title = std::move(title);
}
void Window::resize(Size size) const {
    auto& host = *application().state_;
    host.verify_active();
    check(domleaf_window_resize(host.engine, data_->id, size.width, size.height));
}
void Window::set_state(WindowState value) const {
    auto& host = *application().state_;
    host.verify_active();
    check(domleaf_window_set_state(host.engine, data_->id, static_cast<uint32_t>(value)));
}

Operation Window::get_clipboard_text(Completion<std::optional<std::string>> complete) const {
    auto& state_ = application().state_;
    auto window = data_->id;
    state_->verify_active();
    return state_->submit<std::optional<std::string>>(std::move(complete), [](const void* payload) -> std::optional<std::string> {
        if (!payload) return std::nullopt;
        return std::string(text(*static_cast<const DomleafStringView*>(payload)));
    }, [window](auto* engine, auto callbacks, auto* id) {
        return domleaf_clipboard_get_text(engine, window, callbacks, id);
    });
}

Operation Window::set_clipboard_text(std::string_view value, Completion<void> complete) const {
    auto& state_ = application().state_;
    auto window = data_->id;
    state_->verify_active();
    return state_->submit<void>(std::move(complete), [](const void*) { return std::monostate{}; },
        [window, value](auto* engine, auto callbacks, auto* id) {
            return domleaf_clipboard_set_text(engine, window, bytes(value), callbacks, id);
        });
}

Operation Window::request_close(Completion<bool> complete) const {
    auto& host = *application().state_;
    host.verify_active();
    auto operation = host.submit<bool>(std::move(complete), [](const void* result) { return *static_cast<const uint8_t*>(result) != 0; },
        [id = data_->id](auto* engine, auto callbacks, auto* operation) { return domleaf_window_request_close(engine, id, callbacks, operation); });
    if (data_->lifecycle == WindowLifecycle::opening) {
        data_->lifecycle = WindowLifecycle::closed;
    }
    return operation;
}

Operation Application::request_exit(Completion<bool> complete) {
    state_->verify_active();
    return state_->submit<bool>(std::move(complete), [](const void* result) { return *static_cast<const uint8_t*>(result) != 0; }, domleaf_request_exit);
}

void Application::quit() {
    state_->verify_active();
    {
        std::lock_guard lock(state_->queue_mutex);
        state_->stopping = true;
    }
    check(domleaf_quit(state_->engine));
    if (state_->loop == State::Loop::ready) {
        for (auto& [_, record] : state_->windows) record->lifecycle = WindowLifecycle::closed;
        state_->windows.clear();
    }
}

Operation Window::with_document(Completion<Document*> complete) const {
    auto& state_ = application().state_;
    auto window = data_->id;
    state_->verify_active();
    return state_->submit<Document*>(std::move(complete), [](const void* value, auto& deliver) {
        detail::DomAccess scope(static_cast<DomleafDocument*>(const_cast<void*>(value)));
        auto document = scope.document();
        deliver(&document);
    }, [window](auto* engine, auto callbacks, auto* id) {
        return domleaf_window_update_dom(engine, window, callbacks, id);
    });
}

void Application::run() {
    auto& host = *state_;
    host.verify_thread();
    {
        std::lock_guard lock(host.queue_mutex);
        if (host.loop != State::Loop::ready) {
            throw Error(ErrorCode::invalid_state, "The Domleaf application can run once.");
        }
        host.loop = State::Loop::running;
    }
    const auto status = domleaf_run(host.engine);
    std::deque<std::function<void()>> abandoned;
    {
        std::lock_guard lock(host.queue_mutex);
        host.loop = State::Loop::ended;
        abandoned.swap(host.queue);
    }
    for (auto& [_, record] : host.windows) {
        if (record->decision) record->decision->active = false;
        record->lifecycle = WindowLifecycle::closed;
        if (record->ever_opened) {
            try { record->closed.fire(); }
            catch (...) { if (!host.failure) host.failure = std::current_exception(); }
        }
    }
    host.windows.clear();
    if (host.failure) {
        std::rethrow_exception(host.failure);
    }
    check(status);
}

void Application::changed(const Model& model, std::string_view property) {
    auto& host = *state_;
    host.verify_active();
    if (const auto entry = host.ids.find(&model); entry != host.ids.end()) {
        check(domleaf_model_changed(host.engine, entry->second, bytes(property)));
    }
}

Operation Dispatcher::schedule(Completion<void> complete) {
    return app_.state_->submit<void>(std::move(complete), [](const void*) { return std::monostate{}; }, domleaf_dispatch);
}

bool Dispatcher::post(std::function<void()> action) {
    if (!action) {
        throw Error(ErrorCode::invalid_argument, "Posting work requires an action.");
    }
    auto& host = *app_.state_;
    std::unique_lock lock(host.queue_mutex);
    if (host.stopping || host.loop == Application::State::Loop::ended) {
        return false;
    }
    host.queue.push_back(std::move(action));
    const auto status = domleaf_wake(host.engine);
    if (status != DOMLEAF_STATUS_OK) {
        action.swap(host.queue.back());
        host.queue.pop_back();
        lock.unlock();
        if (status == DOMLEAF_STATUS_INVALID_STATE) return false;
        check(status);
    }
    return true;
}

}
