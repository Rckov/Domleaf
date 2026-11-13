#pragma once

#include <domleaf/property_model.hpp>

#include <type_traits>

namespace taskmgr {

using PostOperation = std::function<void(std::function<void()>, std::function<void(std::string)>)>;

class Page : public domleaf::PropertyModel {
protected:
    explicit Page(domleaf::Application& app) : PropertyModel(app), app_(app) {}

    template<class T>
    void expose(std::string name, const T& field) {
        bind_read_only(std::move(name), [&field]() -> const T& { return field; });
    }

    std::shared_ptr<domleaf::Command> command(
        std::string name, domleaf::Command::Action action, domleaf::Command::Predicate enabled = {}) {
        auto result = std::make_shared<domleaf::Command>(std::move(action), std::move(enabled));
        bind_read_only(std::move(name), [result] { return result; });
        return result;
    }

    template<class T>
    void assign(T& field, std::type_identity_t<T> value, std::string_view name) {
        if (field != value) {
            field = std::move(value);
            app_.changed(*this, name);
        }
    }

    template<class Refresh>
    void bind_search(std::string& field, Refresh refresh) {
        bind("Search", [&field]() -> const std::string& { return field; },
             [&field, refresh = std::move(refresh)](std::string value) {
                 if (field != value) {
                     field = std::move(value);
                     refresh();
                 }
             });
    }

    domleaf::Application& app_;
};

}