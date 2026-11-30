#pragma once

#include <domleaf/observable_model.hpp>

namespace domleaf {
/// A collection exposed to page bindings. Read and modify it on the UI thread.
/// @tparam T Collection element type.
template<detail::PropertyValue T>
class ListModel final : public Model {
public:
    /// Creates a collection containing the supplied items.
    /// @param app Application that owns this model.
    /// @param items Initial collection contents.
    ListModel(Application& app, std::vector<T> items = {}) : runtime_(app), items_(std::move(items)) {}

    /// Copy construction is disabled.
    ListModel(const ListModel&) = delete;

    /// Copy assignment is disabled.
    ListModel& operator=(const ListModel&) = delete;

    /// Reads the number of items.
    /// @return Current collection length.
    std::optional<std::size_t> size() const override { runtime_.active(); return items_.size(); }

    /// Reads the item at a zero-based index.
    /// @param i Zero-based item position.
    /// @throws Error If the index is out of range or the application cannot be accessed on this thread.
    /// @return The item as a binding value.
    Value at(std::size_t i) const override { check_index(i, false); return detail::write_property_value(static_cast<T>(items_[i])); }

    /// Copies the collection on the UI thread.
    /// @return An independent copy of the item vector.
    std::vector<T> snapshot() const { runtime_.active(); return items_; }

    /// Replaces one item and notifies bindings.
    /// @param value Value to store.
    /// @param i Zero-based item position.
    /// @throws Error If the index is out of range or the application cannot be accessed on this thread.
    void replace(std::size_t i, T value) { check_index(i, false); items_[i] = std::move(value); changed(); }

    /// Replaces all items and notifies bindings.
    /// @param values Replacement contents.
    void replace(std::vector<T> values) { runtime_.active(); items_ = std::move(values); changed(); }

    /// Inserts an item before the index, or appends at the collection length.
    /// @param value Value to store.
    /// @param i Zero-based item position.
    /// @throws Error If the index is out of range or the application cannot be accessed on this thread.
    void insert(std::size_t i, T value) { check_index(i, true); items_.insert(items_.begin() + i, std::move(value)); changed(); }

    /// Removes one item and notifies bindings.
    /// @param i Zero-based item position.
    /// @throws Error If the index is out of range or the application cannot be accessed on this thread.
    void erase(std::size_t i) { check_index(i, false); items_.erase(items_.begin() + i); changed(); }

    /// Removes all items and notifies bindings.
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
