#pragma once

#include <domleaf/detail/property_value.hpp>
#include <thread>

namespace domleaf {
namespace detail {
// A model may outlive its engine. All user access first checks affinity and runtime lifetime.
class ModelRuntime {
public:
    DOMLEAF_HOST_API explicit ModelRuntime(Application& app);
    DOMLEAF_HOST_API Application& active() const;
private:
    Application* app_;
    std::weak_ptr<OperationOwner> owner_;
    std::thread::id thread_;
};
}
class ObservableModel;

/// A typed handle to a model property. Access requires the live model and its application thread.
/// @tparam T Bound property type.
template<detail::PropertyValue T>
class Property final {
public:
    /// Reads the current property value.
    /// @throws Error If the model or application has expired, or the caller is on another thread.
    /// @return A copy of the stored value.
    T get() const { auto slot = checked(); return slot->value; }

    /// Stores a value and invalidates bindings to this property.
    /// @param value Value to store.
    /// @throws Error If the model or application has expired, or the caller is on another thread.
    void set(T value) const {
        auto slot = checked();
        slot->value = std::move(value);
        slot->runtime.active().changed(*slot->model, slot->name);
    }
private:
    friend class ObservableModel;
    struct Slot { detail::ModelRuntime runtime; Model* model; std::string name; T value; };
    explicit Property(const std::shared_ptr<Slot>& slot) : slot_(slot) {}
    std::shared_ptr<Slot> checked() const {
        auto slot = slot_.lock();
        if (!slot) throw Error(ErrorCode::disposed, "The property's model was destroyed.");
        slot->runtime.active();
        return slot;
    }
    std::weak_ptr<Slot> slot_;
};

/// Base class for models with named properties and commands.
class ObservableModel : public Model {
public:
    /// Associates the model with its application.
    /// @param app Application that owns this model.
    explicit ObservableModel(Application& app) : runtime_(app) {}

    /// Copy construction is disabled.
    ObservableModel(const ObservableModel&) = delete;

    /// Copy assignment is disabled.
    ObservableModel& operator=(const ObservableModel&) = delete;

    /// Reads a registered property.
    /// @param name Name of the property exposed to bindings.
    /// @return The value exposed to bindings.
    DOMLEAF_HOST_API Value get(std::string_view name) const override;

    /// Writes a registered, writable property and notifies bindings.
    /// @param name Name of the property exposed to bindings.
    /// @param value Value to store.
    DOMLEAF_HOST_API void set(std::string_view name, const Value& value) override;
protected:
    /// Defines a writable property with its initial value.
    /// @tparam T Bound property type.
    /// @param name Name of the property exposed to bindings.
    /// @param value Value to store.
    /// @return A typed handle that expires with the model.
    /// @throws Error If the name is empty or already registered, or the application cannot be accessed on this thread.
    template<detail::PropertyValue T>
    Property<T> define_property(std::string name, T value) {
        runtime_.active();
        using Slot = typename Property<T>::Slot;
        auto slot = std::make_shared<Slot>(Slot{runtime_, this, name, std::move(value)});
        Property<T> handle(slot);
        add(std::move(name), [slot] { return detail::write_property_value(slot->value); },
            [handle](const Value& incoming) {
                auto converted = detail::read_property_value<T>(incoming);
                if (!converted) throw Error(ErrorCode::invalid_argument, "Incompatible property value.");
                handle.set(std::move(*converted));
            });
        return handle;
    }

    /// Defines a read-only property evaluated by its getter.
    /// @tparam Getter Read-only property getter type.
    /// @param name Name of the property exposed to bindings.
    /// @param getter Function evaluated when the property is read.
    /// @throws Error If the name is empty or already registered, or the application cannot be accessed on this thread.
    template<class Getter>
    void define_computed(std::string name, Getter getter) {
        add(std::move(name), [get = std::move(getter)]() mutable { return detail::write_property_value(std::invoke(get)); }, {});
    }

    /// Defines a command that markup can invoke by name.
    /// @tparam Action Callable type.
    /// @param action Callable to execute.
    /// @param name Name of the property exposed to bindings.
    /// @param enabled Optional availability predicate.
    /// @return Shared ownership of the registered command.
    /// @throws Error If the name is empty or already registered, or the application cannot be accessed on this thread.
    template<class Action>
    auto define_command(std::string name, Action action, Command::Predicate enabled = {}) {
        auto command = std::make_shared<Command>(std::move(action), std::move(enabled));
        define_computed(std::move(name), [command] { return command; });
        return command;
    }

    /// Requests reevaluation of bindings that depend on the command.
    /// @param command Command whose availability has changed.
    void invalidate_command(const std::shared_ptr<Command>& command) {
        if (!command) throw Error(ErrorCode::invalid_argument, "Missing command.");
        runtime_.active().changed(*command);
    }
private:
    using Getter = std::function<Value()>;
    using Setter = std::function<void(const Value&)>;
    struct Entry { Getter read; Setter write; };
    DOMLEAF_HOST_API void add(std::string name, Getter getter, Setter setter);
    detail::ModelRuntime runtime_;
    std::map<std::string, Entry, std::less<>> entries_;
};
}
