#pragma once

#include <domleaf/observable_model.hpp>

namespace domleaf {
// An observable collection with UI-affine reads and writes. snapshot() copies the container.
template<detail::PropertyValue T>
class ListModel final : public Model {
public:
    ListModel(Application& app, std::vector<T> items = {}) : runtime_(app), items_(std::move(items)) {}
    ListModel(const ListModel&) = delete;
    ListModel& operator=(const ListModel&) = delete;
    std::optional<std::size_t> size() const override { runtime_.active(); return items_.size(); }
    Value at(std::size_t i) const override { check_index(i, false); return detail::write_property_value(static_cast<T>(items_[i])); }
    std::vector<T> snapshot() const { runtime_.active(); return items_; }
    void replace(std::size_t i, T value) { check_index(i, false); items_[i] = std::move(value); changed(); }
    void replace(std::vector<T> values) { runtime_.active(); items_ = std::move(values); changed(); }
    void insert(std::size_t i, T value) { check_index(i, true); items_.insert(items_.begin() + i, std::move(value)); changed(); }
    void erase(std::size_t i) { check_index(i, false); items_.erase(items_.begin() + i); changed(); }
    void clear() { runtime_.active(); items_.clear(); changed(); }
private:
    void check_index(std::size_t i, bool allow_end) const {
        runtime_.active();
        if (i > items_.size() || (!allow_end && i == items_.size())) throw Error(ErrorCode::invalid_argument, "List index out of range.");
    }
    void changed() { runtime_.active().changed(*this); }
    detail::ModelRuntime runtime_;
    std::vector<T> items_;
};
}
