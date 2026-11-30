#pragma once

#include <domleaf/dom.hpp>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <variant>

namespace domleaf {

class Model;
/// Shared ownership of a host model exposed to the engine.
using ModelPtr = std::shared_ptr<Model>;

/// A scalar, UTF-8 string, null or shared model reference used in bindings.
/// Strings are UTF-8. An empty ModelPtr is sent to the engine as null.
using Value = std::variant<std::monostate, bool, std::int64_t, double, std::string, ModelPtr>;

/// Base class for a model read or written by markup.
/// Domleaf calls models on the UI thread. Form input writes UTF-8 strings (including "true" and "false" for checkboxes), while list, tree and tab selection writes the selected value.
class Model {
public:
    /// Releases resources owned by the model.
    virtual ~Model() = default;

    /// Reads a named property.
    /// @param name Name of the property exposed to bindings.
    /// @return The value exposed to bindings.
    /// @throws std::invalid_argument The default implementation has no readable properties.
    virtual DOMLEAF_HOST_API Value get(std::string_view name) const;

    /// Assigns a value to a named property.
    /// @param name Name of the property exposed to bindings.
    /// @param value Value to store.
    /// @throws std::invalid_argument The default implementation has no writable properties.
    virtual DOMLEAF_HOST_API void set(std::string_view name, const Value& value);

    /// Reports whether this model can be enumerated.
    /// A model is iterable when size() returns its item count and at() supplies those items.
    /// @return Item count, or an empty optional for a noncollection model.
    virtual DOMLEAF_HOST_API std::optional<std::size_t> size() const;

    /// Reads one collection item.
    /// @param index Zero-based item position.
    /// @return The binding value at the specified index.
    /// @throws std::invalid_argument The default model is not a collection.
    virtual DOMLEAF_HOST_API Value at(std::size_t index) const;

    /// Formats the model for use as text.
    /// @return UTF-8 display text.
    virtual DOMLEAF_HOST_API std::string display() const;

    /// Compares the model with another model.
    /// @param other Model to compare with this instance.
    /// @return True when the models compare equal.
    virtual DOMLEAF_HOST_API bool equals(const Model& other) const;
};

/// A bindable action with an optional availability predicate.
class Command final : public Model {
public:
    /// Handles a command argument.
    using Action = std::function<void(const Value&)>;

    /// Handles a command argument and the originating DOM event.
    using EventAction = std::function<void(const Value&, DomEvent&)>;

    /// Tests whether the command can execute for an argument.
    using Predicate = std::function<bool(const Value&)>;

    /// Creates a command that receives the bound argument.
    /// @param action Callable to execute.
    /// @param enabled Optional availability predicate.
    /// @throws std::invalid_argument If the action is empty.
    explicit DOMLEAF_HOST_API Command(Action action, Predicate enabled = {});

    /// Creates a command that also receives a live DOM event.
    /// @tparam Callback Event-aware callable type.
    /// @param action Callable to execute.
    /// @param enabled Optional availability predicate.
    /// @throws std::invalid_argument If the action is empty.
    template<class Callback>
    requires std::invocable<Callback&, const Value&, DomEvent&> && (!std::invocable<Callback&, const Value&>)
    explicit Command(Callback action, Predicate enabled = {})
        : event_action_(std::move(action)), enabled_(std::move(enabled)) {
        if (!event_action_) {
            throw std::invalid_argument("A command requires an action.");
        }
    }

    /// Tests whether the command is enabled for an argument.
    /// @param parameter Argument from the command binding.
    /// @return True when execution is enabled.
    DOMLEAF_HOST_API bool can_execute(const Value& parameter) const;

    /// Invokes the command with its bound argument.
    /// Event-aware commands require the overload supplying a live DOM event.
    /// @param parameter Argument from the command binding.
    /// @throws std::logic_error If this command requires a DOM event.
    DOMLEAF_HOST_API void execute(const Value& parameter) const;

    /// Invokes the command with its bound argument and event.
    /// @param parameter Argument from the command binding.
    /// @param event Live DOM event for this invocation.
    DOMLEAF_HOST_API void execute(const Value& parameter, DomEvent& event) const;

private:
    Action action_;
    EventAction event_action_;
    Predicate enabled_;
};

}
