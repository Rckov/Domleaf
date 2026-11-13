#pragma once

#include <domleaf/application.hpp>

#include <initializer_list>
#include <utility>

namespace taskmgr {

using domleaf::ModelPtr;
using domleaf::Value;

class Record : public domleaf::Model {
public:
    using Fields = std::map<std::string, Value, std::less<>>;

    explicit Record(Fields fields = {});
    Value get(std::string_view name) const override;

private:
    Fields fields_;
};

class List final : public domleaf::Model {
public:
    explicit List(std::vector<Value> values = {});
    Value get(std::string_view name) const override;
    std::optional<std::size_t> size() const override;
    Value at(std::size_t index) const override;
    const std::vector<Value>& values() const noexcept;

private:
    std::vector<Value> values_;
};

using Row = std::shared_ptr<Record>;

Row record(Record::Fields values = {});
ModelPtr list(std::vector<Value> values = {});
std::string_view string(const Value& value);
const List& items(const Value& value);
std::optional<double> number(const Value& value);

template<class T>
Value nullable(const std::optional<T>& value) {
    return value ? Value(*value) : Value{};
}

}