#pragma once

#include <domleaf/detail/property_value.hpp>

namespace domleaf {

// A model with named properties. The application must outlive any call that writes a property.
// Register properties when constructing the model. Bound fields must belong to the model or
// otherwise stay alive as long as the binding.
class PropertyModel : public Model {
public:
    explicit DOMLEAF_HOST_API PropertyModel(Application& application);
    PropertyModel(const PropertyModel&) = delete;
    PropertyModel& operator=(const PropertyModel&) = delete;

    DOMLEAF_HOST_API Value get(std::string_view name) const override;
    DOMLEAF_HOST_API void set(std::string_view name, const Value& value) override;

protected:
    // Registers a read-only command property. Notify changes to its predicate with
    // Application::changed on the returned command.
    DOMLEAF_HOST_API std::shared_ptr<Command> bind_command(std::string name, Command::Action action, Command::Predicate enabled = {});
    template<class Callback>
    requires std::invocable<Callback&, const Value&, DomEvent&> && (!std::invocable<Callback&, const Value&>)
    std::shared_ptr<Command> bind_command(std::string name, Callback action, Command::Predicate enabled = {}) {
        auto command = std::make_shared<Command>(std::move(action), std::move(enabled));
        bind_read_only(std::move(name), [command] { return command; });
        return command;
    }

    // Supports bool, standard signed and unsigned integers, float, double, UTF-8 strings,
    // optional scalars, shared pointers to models, and Value. Integers exposed to a page
    // must fit in int64_t.
    template<detail::PropertyValue T>
    void bind(std::string name, T& field) {
        bind(std::move(name), [&field]() -> const T& { return field; },
             [&field](T value) { field = std::move(value); });
    }

    template<class Getter>
    requires detail::PropertyValue<std::remove_cvref_t<std::invoke_result_t<Getter&>>>
    void bind_read_only(std::string name, Getter getter) {
        add_property(std::move(name), [getter = std::move(getter)]() mutable {
            return detail::write_property_value(std::invoke(getter));
        }, {});
    }

    // The getter determines the property type. A write converts the incoming value first,
    // then calls the setter and notifies Domleaf. Setters that update other properties
    // notify those changes with Application::changed.
    template<class Getter, class Setter>
    requires detail::PropertyValue<std::remove_cvref_t<std::invoke_result_t<Getter&>>> &&
             std::invocable<Setter&, std::remove_cvref_t<std::invoke_result_t<Getter&>>>
    void bind(std::string name, Getter getter, Setter setter) {
        using T = std::remove_cvref_t<std::invoke_result_t<Getter&>>;
        add_property(std::move(name), [getter = std::move(getter)]() mutable {
            return detail::write_property_value(std::invoke(getter));
        }, [setter = std::move(setter)](const Value& value) mutable {
            auto converted = detail::read_property_value<T>(value);
            if (!converted) {
                return false;
            }
            std::invoke(setter, std::move(*converted));
            return true;
        });
    }

private:
    using Getter = std::function<Value()>;
    using Setter = std::function<bool(const Value&)>;

    struct Property {
        Getter get;
        Setter set;
    };

    DOMLEAF_HOST_API void add_property(std::string name, Getter getter, Setter setter);

    Application& application_;
    std::map<std::string, Property, std::less<>> properties_;
};

}
