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
using ModelPtr = std::shared_ptr<Model>;
// Strings are UTF-8. An empty ModelPtr is sent to the engine as null.
using Value = std::variant<std::monostate, bool, std::int64_t, double, std::string, ModelPtr>;

// Domleaf calls models on the UI thread. Form input writes UTF-8 strings (including "true"
// and "false" for checkboxes), while list, tree and tab selection writes the selected value.
class Model {
public:
    virtual ~Model() = default;
    virtual DOMLEAF_HOST_API Value get(std::string_view name) const;
    virtual DOMLEAF_HOST_API void set(std::string_view name, const Value& value);
    // A model is iterable when size() returns its item count and at() supplies those items.
    virtual DOMLEAF_HOST_API std::optional<std::size_t> size() const;
    virtual DOMLEAF_HOST_API Value at(std::size_t index) const;
    virtual DOMLEAF_HOST_API std::string display() const;
    virtual DOMLEAF_HOST_API bool equals(const Model& other) const;
};

class Command final : public Model {
public:
    using Action = std::function<void(const Value&)>;
    using EventAction = std::function<void(const Value&, DomEvent&)>;
    using Predicate = std::function<bool(const Value&)>;

    explicit DOMLEAF_HOST_API Command(Action action, Predicate enabled = {});
    template<class Callback>
    requires std::invocable<Callback&, const Value&, DomEvent&> && (!std::invocable<Callback&, const Value&>)
    explicit Command(Callback action, Predicate enabled = {})
        : event_action_(std::move(action)), enabled_(std::move(enabled)) {
        if (!event_action_) {
            throw std::invalid_argument("A command requires an action.");
        }
    }
    DOMLEAF_HOST_API bool can_execute(const Value& parameter) const;
    // Event-aware commands require the overload supplying a live DOM event.
    DOMLEAF_HOST_API void execute(const Value& parameter) const;
    DOMLEAF_HOST_API void execute(const Value& parameter, DomEvent& event) const;

private:
    Action action_;
    EventAction event_action_;
    Predicate enabled_;
};

}
