#include <domleaf/observable_model.hpp>

namespace domleaf {
Value ObservableModel::get(std::string_view name) const {
    runtime_.active();
    const auto it = entries_.find(name);
    return it == entries_.end() ? Model::get(name) : it->second.read();
}
void ObservableModel::set(std::string_view name, const Value& value) {
    runtime_.active();
    const auto it = entries_.find(name);
    if (it == entries_.end() || !it->second.write) return Model::set(name, value);
    it->second.write(value);
}
void ObservableModel::add(std::string name, Getter getter, Setter setter) {
    runtime_.active();
    if (name.empty() || !entries_.try_emplace(std::move(name), Entry{std::move(getter), std::move(setter)}).second)
        throw Error(ErrorCode::invalid_argument, "Empty or duplicate model property name.");
}
}
