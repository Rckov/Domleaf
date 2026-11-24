#pragma once

#include <domleaf/export.hpp>

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace domleaf {
namespace detail { struct DomScope; class DomAccess; }

struct Point { double x, y; };
struct Rect { double x, y, width, height; };
class Document;
class DomEvent;

// Nodes belong to the supplying callback. Copies expire when it returns, and
// deleted nodes cannot be accessed again. DOM operations require that callback's thread.
// Equality compares identity within one callback and remains valid after it returns.
class Node {
public:
    bool operator==(const Node& other) const = default;
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;
    DOMLEAF_HOST_API std::optional<Node> parent() const;
    DOMLEAF_HOST_API std::vector<Node> children() const;
    DOMLEAF_HOST_API std::string tag() const;
    DOMLEAF_HOST_API std::string text() const;
    DOMLEAF_HOST_API void set_text(std::string_view text) const;
    DOMLEAF_HOST_API std::optional<std::string> attribute(std::string_view name) const;
    DOMLEAF_HOST_API void set_attribute(std::string_view name, std::string_view value) const;
    DOMLEAF_HOST_API void remove_attribute(std::string_view name) const;
    DOMLEAF_HOST_API void append(const Node& child) const;
    DOMLEAF_HOST_API void insert_before(const Node& child, const Node& before) const;
    DOMLEAF_HOST_API void remove() const;
    DOMLEAF_HOST_API void focus() const;
    DOMLEAF_HOST_API Rect rect() const;
    DOMLEAF_HOST_API Point scroll_position() const;
    DOMLEAF_HOST_API void scroll_to(double x, double y) const;
    DOMLEAF_HOST_API void scroll_into_view() const;

private:
    friend class Document;
    friend class DomEvent;
    friend class detail::DomAccess;
    Node(std::shared_ptr<detail::DomScope> scope, std::uint64_t node);
    void verify_owner(const Node& other) const;
    std::shared_ptr<detail::DomScope> scope_;
    std::uint64_t node_;
};

// Access is scoped to update_dom or an event callback, including every returned element.
// Mutations do not write the model or compile bindings. Binding refreshes can overwrite
// bound values. Detached creations are discarded at callback exit. Geometry and scrolling
// use CSS pixels; geometry describes the latest layout, not unlaid-out mutations.
class Document {
public:
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;
    DOMLEAF_HOST_API Node create_element(std::string_view tag) const;
    DOMLEAF_HOST_API Node create_text(std::string_view text) const;
    DOMLEAF_HOST_API void clear_focus() const;
    DOMLEAF_HOST_API Point scroll_position() const;
    DOMLEAF_HOST_API void scroll_to(double x, double y) const;

private:
    friend class DomEvent;
    friend class detail::DomAccess;
    explicit Document(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
};

// Data fields are a copyable snapshot. DOM access and cancellation expire with the callback.
// Modifiers: Shift=1, Control=2, Alt=4, Meta=8, CapsLock=16, NumLock=32, AltGraph=64.
// Pointer type: none=0, mouse=1, pen=2, touch=3. Delta mode: pixels=0, lines=1.
class DomEvent {
public:
    std::string type, key, code, text, value;
    std::uint64_t pointer_id = 0;
    std::uint32_t modifiers = 0, location = 0, pointer_type = 0, buttons = 0, delta_mode = 0;
    std::int32_t button = 0;
    double client_x = 0, client_y = 0, page_x = 0, page_y = 0, screen_x = 0, screen_y = 0;
    double offset_x = 0, offset_y = 0, delta_x = 0, delta_y = 0;
    double pressure = 0, tangential_pressure = 0, tilt_x = 0, tilt_y = 0, twist = 0, altitude = 0, azimuth = 0;
    bool cancelable = false, repeat = false, is_composing = false, is_primary = false;

    DOMLEAF_HOST_API Document document() const;
    DOMLEAF_HOST_API Node target() const;
    DOMLEAF_HOST_API Node current_target() const;
    DOMLEAF_HOST_API bool default_prevented() const;
    // Has no effect for a noncancelable event. Throws if used after the callback.
    DOMLEAF_HOST_API void prevent_default() const;

private:
    friend class detail::DomAccess;
    explicit DomEvent(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
    std::uint64_t target_ = 0, current_target_ = 0;
};

}
