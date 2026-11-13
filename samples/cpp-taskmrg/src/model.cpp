#include "model.hpp"

namespace taskmgr {

Record::Record(Fields fields) : fields_(std::move(fields)) {}

Value Record::get(std::string_view name) const {
    if (const auto field = fields_.find(name); field != fields_.end()) {
        return field->second;
    }
    return Model::get(name);
}

List::List(std::vector<Value> values) : values_(std::move(values)) {}

Value List::get(std::string_view name) const {
    if (name == "Count") {
        return static_cast<std::int64_t>(values_.size());
    }
    return Model::get(name);
}

std::optional<std::size_t> List::size() const { return values_.size(); }
Value List::at(std::size_t index) const { return values_.at(index); }
const std::vector<Value>& List::values() const noexcept { return values_; }

Row record(Record::Fields values) { return std::make_shared<Record>(std::move(values)); }
ModelPtr list(std::vector<Value> values) { return std::make_shared<List>(std::move(values)); }

std::string_view string(const Value& value) {
    return std::get<std::string>(value);
}

const List& items(const Value& value) {
    return dynamic_cast<const List&>(*std::get<ModelPtr>(value));
}

std::optional<double> number(const Value& value) {
    if (auto integer = std::get_if<std::int64_t>(&value)) {
        return static_cast<double>(*integer);
    }
    if (auto real = std::get_if<double>(&value)) {
        return *real;
    }
    return std::nullopt;
}

}