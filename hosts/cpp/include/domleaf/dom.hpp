#pragma once
#include <concepts>

#include <domleaf/export.hpp>

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace domleaf {
namespace detail { struct DomScope; class DomAccess; }

/// Position in CSS pixels.
struct Point {
    double x, ///< Horizontal coordinate.

           y; ///< Vertical coordinate.
};

/// Rectangle in CSS pixels from the most recent layout.
struct Rect {
    double x, ///< Left edge.

           y, ///< Top edge.

           width, ///< Horizontal extent.

           height; ///< Vertical extent.
};
class Document;
class DomEvent;

/// Handle to a node in the current DOM callback.
/// Nodes belong to the supplying callback. Copies expire when it returns, and deleted nodes cannot be accessed again. DOM operations require that callback's thread. Equality compares identity within one callback and remains valid after it returns.
class Node {
public:
    /// Compares document scope and node identity.
    /// @param other Handle to compare.
    /// @return True when both handles identify the same node in the same scope.
    bool operator==(const Node& other) const = default;

    /// Finds the first matching descendant.
    /// @param selector CSS selector to match.
    /// @return A node handle, or an empty optional.
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;

    /// Collects matching descendants in document order.
    /// @param selector CSS selector to match.
    /// @return A snapshot of callback-scoped node handles.
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;

    /// Looks up the parent node.
    /// @return The parent, or an empty optional.
    DOMLEAF_HOST_API std::optional<Node> parent() const;

    /// Reads the node's immediate children.
    /// @return Handles in document order.
    DOMLEAF_HOST_API std::vector<Node> children() const;

    /// Reads the element tag.
    /// @return The tag name in UTF-8.
    DOMLEAF_HOST_API std::string tag() const;

    /// Reads the node's text content.
    /// @return A copy of the UTF-8 text.
    DOMLEAF_HOST_API std::string text() const;

    /// Replaces the node's text content.
    /// @param text Plain text to place on the clipboard, including an empty string.
    DOMLEAF_HOST_API void set_text(std::string_view text) const;

    /// Reads an attribute.
    /// @param name UTF-8 attribute name.
    /// @return Its UTF-8 value, or an empty optional if absent.
    DOMLEAF_HOST_API std::optional<std::string> attribute(std::string_view name) const;

    /// Sets or replaces an attribute.
    /// @param name UTF-8 attribute name.
    /// @param value Value to store.
    DOMLEAF_HOST_API void set_attribute(std::string_view name, std::string_view value) const;

    /// Removes the named attribute if present.
    /// @param name UTF-8 attribute name.
    DOMLEAF_HOST_API void remove_attribute(std::string_view name) const;

    /// Appends a node as the last child.
    /// @param child Node to insert into this node.
    DOMLEAF_HOST_API void append(const Node& child) const;

    /// Inserts a node before an existing child.
    /// @param child Node to insert into this node.
    /// @param before Child before which to insert the node.
    DOMLEAF_HOST_API void insert_before(const Node& child, const Node& before) const;

    /// Removes this node and its subtree.
    DOMLEAF_HOST_API void remove() const;

    /// Requests keyboard focus for this node.
    DOMLEAF_HOST_API void focus() const;

    /// Reads the bounds from the most recent layout.
    /// @return The bounding rectangle in CSS pixels.
    DOMLEAF_HOST_API Rect rect() const;

    /// Reads the scroll offset.
    /// @return The horizontal and vertical offsets in CSS pixels.
    DOMLEAF_HOST_API Point scroll_position() const;

    /// Sets the scroll offset in CSS pixels.
    /// @param x Horizontal scroll offset in CSS pixels.
    /// @param y Vertical scroll offset in CSS pixels.
    DOMLEAF_HOST_API void scroll_to(double x, double y) const;

    /// Scrolls the containing view to show this node.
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

/// Access to a document during a DOM callback.
/// Access is scoped to update_dom or an event callback, including every returned element. Mutations do not write the model or compile bindings. Binding refreshes can overwrite bound values. Detached creations are discarded at callback exit. Geometry and scrolling use CSS pixels; geometry describes the latest layout, not unlaid-out mutations.
class Document {
public:
    /// Finds the first matching node in the document.
    /// @param selector CSS selector to match.
    /// @return A node handle, or an empty optional.
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;

    /// Collects matching nodes in document order.
    /// @param selector CSS selector to match.
    /// @return A snapshot of callback-scoped handles.
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;

    /// Creates a detached element.
    /// @param tag Tag name used in markup.
    /// @return The new element, valid in this callback.
    DOMLEAF_HOST_API Node create_element(std::string_view tag) const;

    /// Creates a detached text node.
    /// @param text Plain text to place on the clipboard, including an empty string.
    /// @return The new text node, valid in this callback.
    DOMLEAF_HOST_API Node create_text(std::string_view text) const;

    /// Clears keyboard focus.
    DOMLEAF_HOST_API void clear_focus() const;

    /// Reads the viewport scroll offset.
    /// @return Viewport coordinates in CSS pixels.
    DOMLEAF_HOST_API Point scroll_position() const;

    /// Sets the viewport scroll offset in CSS pixels.
    /// @param x Horizontal scroll offset in CSS pixels.
    /// @param y Vertical scroll offset in CSS pixels.
    DOMLEAF_HOST_API void scroll_to(double x, double y) const;

private:
    friend class DomEvent;
    friend class detail::DomAccess;
    explicit Document(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
};

/// Device category reported by a pointer event.
enum class PointerType : std::uint32_t {
    /// No button, device or modifier is set.
    none,

    /// Input from a mouse.
    mouse,

    /// Input from a pen.
    pen,

    /// Input from a touch surface.
    touch
};

/// Units used for wheel deltas.
enum class ScrollDeltaMode : std::uint32_t {
    /// Wheel deltas are measured in pixels.
    pixels,

    /// Wheel deltas are measured in lines.
    lines
};

/// Physical location of a keyboard key.
enum class KeyboardLocation : std::uint32_t {
    /// Standard key location.
    standard,

    /// Left-hand key.
    left,

    /// Right-hand key.
    right,

    /// Numeric keypad.
    numpad
};

/// Button that caused a pointer event.
enum class MouseButton : std::int32_t {
    /// No button, device or modifier is set.
    none = -1,

    /// Primary button.
    primary,

    /// Auxiliary button.
    auxiliary,

    /// Secondary button.
    secondary,

    /// Back button.
    back,

    /// Forward button.
    forward
};

/// Bit mask of currently pressed pointer buttons.
enum class MouseButtons : std::uint32_t {
    /// No button, device or modifier is set.
    none = 0,

    /// Primary button.
    primary = 1,

    /// Secondary button.
    secondary = 2,

    /// Auxiliary button.
    auxiliary = 4,

    /// Back button.
    back = 8,

    /// Forward button.
    forward = 16
};

/// Modifier keys and lock states active during dispatch.
enum class EventModifiers : std::uint32_t {
    /// No button, device or modifier is set.
    none = 0,

    /// The Shift key is active.
    shift = 1,

    /// The Control key is active.
    control = 2,

    /// The Alt key is active.
    alt = 4,

    /// The platform Meta key is active.
    meta = 8,

    /// Caps Lock is on.
    caps_lock = 16,

    /// Num Lock is on.
    num_lock = 32,

    /// The Alt Graph modifier is active.
    alt_graph = 64
};

/// Combines two flag sets.
/// @tparam T Flag enumeration.
/// @param left First flag set.
/// @param right Second flag set.
/// @return Flags present in either operand.
template<class T> requires (std::same_as<T, MouseButtons> || std::same_as<T, EventModifiers>)
constexpr T operator|(T left, T right) { return static_cast<T>(static_cast<std::uint32_t>(left) | static_cast<std::uint32_t>(right)); }

/// Intersects two flag sets.
/// @tparam T Flag enumeration.
/// @param left First flag set.
/// @param right Second flag set.
/// @return Flags present in both operands.
template<class T> requires (std::same_as<T, MouseButtons> || std::same_as<T, EventModifiers>)
constexpr T operator&(T left, T right) { return static_cast<T>(static_cast<std::uint32_t>(left) & static_cast<std::uint32_t>(right)); }

/// Input event delivered to a command.
/// Data fields are a copyable snapshot. DOM access and cancellation expire with the callback.
class DomEvent {
public:
    /// Event name, logical key, physical key code, input text and control value.
    std::string type, key, code, text, value;

    /// Identifier of the pointer that produced the event.
    std::uint64_t pointer_id = 0;

    /// Modifier keys and lock states.
    EventModifiers modifiers{};

    /// Keyboard location reported by the device.
    KeyboardLocation location{};

    /// Pointer device category.
    PointerType pointer_type{};

    /// Mask of currently pressed pointer buttons.
    MouseButtons buttons{};

    /// Units for the wheel deltas.
    ScrollDeltaMode delta_mode{};

    /// Button associated with this event.
    MouseButton button = MouseButton::none;

    /// Pointer coordinates relative to the viewport, document and screen in CSS pixels.
    double client_x = 0, client_y = 0, page_x = 0, page_y = 0, screen_x = 0, screen_y = 0;

    /// Target-relative coordinates in CSS pixels and wheel movement in delta_mode units.
    double offset_x = 0, offset_y = 0, delta_x = 0, delta_y = 0;

    /// Pointer pressure, tilt and orientation reported by the device.
    double pressure = 0, tangential_pressure = 0, tilt_x = 0, tilt_y = 0, twist = 0, altitude = 0, azimuth = 0;

    /// Cancellation, key repeat, composition and primary pointer flags.
    bool cancelable = false, repeat = false, is_composing = false, is_primary = false;

    /// Accesses the document during this event.
    /// @return A callback-scoped document.
    DOMLEAF_HOST_API Document document() const;

    /// Accesses the original event target.
    /// @return A callback-scoped node.
    DOMLEAF_HOST_API Node target() const;

    /// Accesses the node handling the event.
    /// @return A callback-scoped node.
    DOMLEAF_HOST_API Node current_target() const;

    /// Checks whether the default action was suppressed.
    /// @return True when the event's default action is prevented.
    DOMLEAF_HOST_API bool default_prevented() const;

    /// Suppresses the default action for a cancelable event.
    /// Has no effect for a noncancelable event. Throws if used after the callback.
    DOMLEAF_HOST_API void prevent_default() const;

private:
    friend class detail::DomAccess;
    explicit DomEvent(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
    std::uint64_t target_ = 0, current_target_ = 0;
};

}
