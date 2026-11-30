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

template<detail::PropertyValue T>
class Property final {
public:
    // A copy shares the property. Access after the model or application expires raises Error.
    T get() const { auto slot = checked(); return slot->value; }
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

class ObservableModel : public Model {
public:
    explicit ObservableModel(Application& app) : runtime_(app) {}
    ObservableModel(const ObservableModel&) = delete;
    ObservableModel& operator=(const ObservableModel&) = delete;
    DOMLEAF_HOST_API Value get(std::string_view name) const override;
    DOMLEAF_HOST_API void set(std::string_view name, const Value& value) override;
protected:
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
    template<class Getter>
    void define_computed(std::string name, Getter getter) {
        add(std::move(name), [get = std::move(getter)]() mutable { return detail::write_property_value(std::invoke(get)); }, {});
    }
    template<class Action>
    auto define_command(std::string name, Action action, Command::Predicate enabled = {}) {
        auto command = std::make_shared<Command>(std::move(action), std::move(enabled));
        define_computed(std::move(name), [command] { return command; });
        return command;
    }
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
