#pragma once

#include <domleaf/property_model.hpp>

namespace taskmgr {

class Controls final : public domleaf::PropertyModel {
public:
    Controls(domleaf::Application& app, domleaf::ModelPtr strings);

private:
    void set_color(domleaf::ModelPtr color);
    void remove_color(const domleaf::ModelPtr& color);
    void set_text(std::string& field, std::string value, std::string_view name);

    domleaf::Application& app_;
    domleaf::ModelPtr colors_;
    domleaf::ModelPtr color_;
    domleaf::ModelPtr folders_;
    domleaf::ModelPtr folder_;
    std::string size_ = "Medium";
    std::string mode_ = "Auto";
    std::string tab_ = "Text";
    std::string name_;
    std::string log_;
    bool notify_ = true;
    bool agree_ = false;
    std::shared_ptr<domleaf::Command> remove_;
};

}