#include <domleaf/diagnostics.hpp>
#include <domleaf/model.hpp>

#include <utility>

namespace domleaf {

Value Model::get(std::string_view name) const {
    throw std::invalid_argument("Unknown property: " + std::string(name));
}

void Model::set(std::string_view name, const Value&) {
    throw std::invalid_argument("Property is not writable: " + std::string(name));
}

std::optional<std::size_t> Model::size() const { return std::nullopt; }

Value Model::at(std::size_t) const {
    throw std::invalid_argument("The model is not a collection.");
}

std::string Model::display() const { return {}; }
bool Model::equals(const Model& other) const { return this == &other; }

Command::Command(Action action, Predicate enabled)
    : action_(std::move(action)), enabled_(std::move(enabled)) {
    if (!action_) {
        throw std::invalid_argument("A command requires an action.");
    }
}

bool Command::can_execute(const Value& parameter) const {
    return !enabled_ || enabled_(parameter);
}

void Command::execute(const Value& parameter) const {
    if (!action_) {
        throw std::logic_error("This command requires a DOM event.");
    }
    action_(parameter);
}

void Command::execute(const Value& parameter, DomEvent& event) const {
    if (event_action_) {
        event_action_(parameter, event);
    } else {
        action_(parameter);
    }
}

Error::Error(ErrorCode code, const std::string& message, std::optional<std::int64_t> native_code)
    : std::runtime_error(message), code_(code), native_code_(native_code) {}

ErrorCode Error::code() const noexcept { return code_; }

}