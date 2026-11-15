#include <domleaf/property_model.hpp>

namespace domleaf {

PropertyModel::PropertyModel(Application& application) : application_(application) {}

std::shared_ptr<Command> PropertyModel::bind_command(
    std::string name, Command::Action action, Command::Predicate enabled) {
    auto command = std::make_shared<Command>(std::move(action), std::move(enabled));
    bind_read_only(std::move(name), [command] { return command; });
    return command;
}

Value PropertyModel::get(std::string_view name) const {
    if (const auto property = properties_.find(name); property != properties_.end()) {
        return property->second.get();
    }
    return Model::get(name);
}

void PropertyModel::set(std::string_view name, const Value& value) {
    const auto property = properties_.find(name);
    if (property == properties_.end() || !property->second.set) {
        Model::set(name, value);
        return;
    }
    if (!property->second.set(value)) {
        throw std::invalid_argument("Value is incompatible with property: " + std::string(name));
    }
    application_.changed(*this, name);
}

void PropertyModel::add_property(std::string name, Getter getter, Setter setter) {
    if (name.empty()) {
        throw std::invalid_argument("A model property requires a name.");
    }
    if (!properties_.try_emplace(name, Property{std::move(getter), std::move(setter)}).second) {
        throw std::invalid_argument("Property already registered: " + name);
    }
}

}