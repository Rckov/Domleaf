#include "dom_internal.hpp"
#include <domleaf/application.hpp>

#include <utility>

namespace domleaf {
namespace {

using detail::bytes;

std::string copy(DomleafStringView value) {
    return value.length ? std::string(reinterpret_cast<const char*>(value.data), value.length) : std::string{};
}

struct OwnedBytes {
    DomleafBytes value{};
    ~OwnedBytes() { domleaf_bytes_free(value); }
    std::string copy() const { return domleaf::copy({value.data, value.length}); }
};

struct OwnedNodes {
    DomleafNodes value{};
    ~OwnedNodes() { domleaf_nodes_free(value); }
};

}

namespace detail {

void check(DomleafStatus status) {
    if (status != DOMLEAF_STATUS_OK) {
        OwnedBytes message{domleaf_last_error_message()};
        std::int64_t native{};
        const bool has_native = domleaf_last_native_error(&native) != 0;
        throw Error(static_cast<ErrorCode>(status), message.copy(), has_native ? std::optional(native) : std::nullopt);
    }
}

DomleafDocument* DomScope::get() const {
    if (thread != std::this_thread::get_id()) {
        throw Error(ErrorCode::wrong_thread, "DOM access requires the callback thread.");
    }
    if (!document) {
        throw Error(ErrorCode::disposed, "DOM access has expired.");
    }
    return document;
}

DomAccess::DomAccess(DomleafDocument* document)
    : scope_(std::make_shared<DomScope>(document)) {}

DomAccess::~DomAccess() {
    if (scope_->event) {
        scope_->prevented = scope_->event->default_prevented != 0;
    }
    scope_->event = nullptr;
    scope_->document = nullptr;
}

Document DomAccess::document() const { return Document(scope_); }

DomEvent DomAccess::event(DomleafEvent& event) const {
    scope_->event = &event;
    return DomEvent(scope_);
}

}

using detail::check;

Node::Node(std::shared_ptr<detail::DomScope> scope, std::uint64_t node)
    : scope_(std::move(scope)), node_(node) {}

void Node::verify_owner(const Node& other) const {
    scope_->get();
    other.scope_->get();
    if (scope_ != other.scope_) {
        throw Error(ErrorCode::invalid_argument, "DOM nodes belong to different callback scopes.");
    }
}

std::optional<Node> Node::query_selector(std::string_view selector) const {
    OwnedNodes nodes;
    check(domleaf_dom_query(scope_->get(), node_, bytes(selector), 1, &nodes.value));
    return nodes.value.length ? std::optional(Node(scope_, nodes.value.data[0])) : std::nullopt;
}

std::vector<Node> Node::query_selector_all(std::string_view selector) const {
    OwnedNodes nodes;
    check(domleaf_dom_query(scope_->get(), node_, bytes(selector), 0, &nodes.value));
    std::vector<Node> result;
    result.reserve(nodes.value.length);
    for (std::size_t i = 0; i < nodes.value.length; ++i) {
        result.push_back(Node(scope_, nodes.value.data[i]));
    }
    return result;
}

std::optional<Node> Node::parent() const {
    std::uint64_t parent{};
    check(domleaf_dom_parent(scope_->get(), node_, &parent));
    return parent ? std::optional(Node(scope_, parent)) : std::nullopt;
}

std::vector<Node> Node::children() const {
    OwnedNodes nodes;
    check(domleaf_dom_children(scope_->get(), node_, &nodes.value));
    std::vector<Node> result;
    result.reserve(nodes.value.length);
    for (std::size_t i = 0; i < nodes.value.length; ++i) {
        result.push_back(Node(scope_, nodes.value.data[i]));
    }
    return result;
}

std::string Node::tag() const {
    OwnedBytes text;
    check(domleaf_dom_tag(scope_->get(), node_, &text.value));
    return text.copy();
}

std::string Node::text() const {
    OwnedBytes text;
    check(domleaf_dom_get_text(scope_->get(), node_, &text.value));
    return text.copy();
}

void Node::set_text(std::string_view text) const {
    check(domleaf_dom_set_text(scope_->get(), node_, bytes(text)));
}

std::optional<std::string> Node::attribute(std::string_view name) const {
    OwnedBytes text;
    std::uint8_t found{};
    check(domleaf_dom_get_attribute(scope_->get(), node_, bytes(name), &text.value, &found));
    return found ? std::optional(text.copy()) : std::nullopt;
}

void Node::set_attribute(std::string_view name, std::string_view value) const {
    check(domleaf_dom_set_attribute(scope_->get(), node_, bytes(name), bytes(value)));
}

void Node::remove_attribute(std::string_view name) const {
    check(domleaf_dom_remove_attribute(scope_->get(), node_, bytes(name)));
}

void Node::append(const Node& child) const {
    verify_owner(child);
    check(domleaf_dom_insert(scope_->get(), node_, child.node_, 0));
}

void Node::insert_before(const Node& child, const Node& before) const {
    verify_owner(child);
    verify_owner(before);
    check(domleaf_dom_insert(scope_->get(), node_, child.node_, before.node_));
}

void Node::remove() const { check(domleaf_dom_remove(scope_->get(), node_)); }
void Node::focus() const { check(domleaf_dom_focus(scope_->get(), node_)); }

Rect Node::rect() const {
    DomleafRect rect{};
    check(domleaf_dom_rect(scope_->get(), node_, &rect));
    return {rect.x, rect.y, rect.width, rect.height};
}

Point Node::scroll_position() const {
    DomleafPoint point{};
    check(domleaf_dom_scroll_position(scope_->get(), node_, &point));
    return {point.x, point.y};
}

void Node::scroll_to(double x, double y) const { check(domleaf_dom_scroll_to(scope_->get(), node_, x, y)); }
void Node::scroll_into_view() const { check(domleaf_dom_scroll_into_view(scope_->get(), node_)); }

Document::Document(std::shared_ptr<detail::DomScope> scope) : scope_(std::move(scope)) {}

std::optional<Node> Document::query_selector(std::string_view selector) const {
    return Node(scope_, 0).query_selector(selector);
}

std::vector<Node> Document::query_selector_all(std::string_view selector) const {
    return Node(scope_, 0).query_selector_all(selector);
}

Node Document::create_element(std::string_view tag) const {
    std::uint64_t node{};
    check(domleaf_dom_create_element(scope_->get(), bytes(tag), &node));
    return Node(scope_, node);
}

Node Document::create_text(std::string_view text) const {
    std::uint64_t node{};
    check(domleaf_dom_create_text(scope_->get(), bytes(text), &node));
    return Node(scope_, node);
}

void Document::clear_focus() const { check(domleaf_dom_focus(scope_->get(), 0)); }
Point Document::scroll_position() const { return Node(scope_, 0).scroll_position(); }
void Document::scroll_to(double x, double y) const { Node(scope_, 0).scroll_to(x, y); }

DomEvent::DomEvent(std::shared_ptr<detail::DomScope> scope) : scope_(std::move(scope)) {
    const auto& source = *scope_->event;
    type = copy(source.type);
    key = copy(source.key);
    code = copy(source.code);
    text = copy(source.text);
    value = copy(source.value);
    target_ = source.target;
    current_target_ = source.current_target;
    pointer_id = source.pointer_id;
    modifiers = static_cast<EventModifiers>(source.modifiers);
    location = static_cast<KeyboardLocation>(source.location);
    pointer_type = static_cast<PointerType>(source.pointer_type);
    buttons = static_cast<MouseButtons>(source.buttons);
    delta_mode = static_cast<ScrollDeltaMode>(source.delta_mode);
    button = static_cast<MouseButton>(source.button);
    client_x = source.client_x;
    client_y = source.client_y;
    page_x = source.page_x;
    page_y = source.page_y;
    screen_x = source.screen_x;
    screen_y = source.screen_y;
    offset_x = source.offset_x;
    offset_y = source.offset_y;
    delta_x = source.delta_x;
    delta_y = source.delta_y;
    pressure = source.pressure;
    tangential_pressure = source.tangential_pressure;
    tilt_x = source.tilt_x;
    tilt_y = source.tilt_y;
    twist = source.twist;
    altitude = source.altitude;
    azimuth = source.azimuth;
    cancelable = source.cancelable != 0;
    repeat = source.repeat != 0;
    is_composing = source.is_composing != 0;
    is_primary = source.is_primary != 0;
}

Document DomEvent::document() const { scope_->get(); return Document(scope_); }
Node DomEvent::target() const { scope_->get(); return Node(scope_, target_); }
Node DomEvent::current_target() const { scope_->get(); return Node(scope_, current_target_); }

bool DomEvent::default_prevented() const {
    if (scope_->thread != std::this_thread::get_id()) {
        throw Error(ErrorCode::wrong_thread, "Event state requires the callback thread.");
    }
    if (scope_->event) {
        scope_->get();
        return scope_->event->default_prevented != 0;
    }
    return scope_->prevented;
}

void DomEvent::prevent_default() const {
    scope_->get();
    if (scope_->event->cancelable) {
        scope_->event->default_prevented = 1;
    }
}

}
