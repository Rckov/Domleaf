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

/// A position in CSS pixels.
struct Point {
    double x, ///< Horizontal coordinate in CSS pixels.

           y; ///< Vertical coordinate in CSS pixels.
};

/// A rectangle in CSS pixels.
struct Rect {
    double x, ///< Horizontal coordinate in CSS pixels.

           y, ///< Vertical coordinate in CSS pixels.

           width, ///< Horizontal extent in CSS pixels.

           height; ///< Vertical extent in CSS pixels.
};
class Document;
class DomEvent;

/// An element or text node borrowed from a Document callback. Deleted nodes cannot be used. Attribute operations require an element; invalid selectors and tree operations throw Error.
class Node {
public:
    /// Compares node identity within one document callback, even after the callback ends.
    /// @param other Node to compare with this handle.
    /// @return True if the handles identify the same node in the same document.
    bool operator==(const Node& other) const = default;

    /// Finds the first match for a CSS selector.
    /// @param selector CSS selector to match.
    /// @return The first matching node, or an empty optional if there is no match.
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;

    /// Collects matches for a CSS selector in document order.
    /// @param selector CSS selector to match.
    /// @return A snapshot of the matching handles, empty when there are no matches.
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;

    /// Parent node, or an empty optional if the node has no parent.
    /// @return The parent, or an empty optional.
    DOMLEAF_HOST_API std::optional<Node> parent() const;

    /// Snapshot of the node's children in document order.
    /// @return Handles in document order.
    DOMLEAF_HOST_API std::vector<Node> children() const;

    /// The element tag, or an empty string for a text node.
    /// @return The tag name in UTF-8.
    DOMLEAF_HOST_API std::string tag() const;

    /// Text content of this node.
    /// @return A copy of the UTF-8 text.
    DOMLEAF_HOST_API std::string text() const;

    /// Replaces the node's text content.
    /// @param text Replacement text for this node.
    DOMLEAF_HOST_API void set_text(std::string_view text) const;

    /// Reads an attribute by name.
    /// @param name Attribute name.
    /// @return The attribute text, or an empty optional if the attribute is absent.
    DOMLEAF_HOST_API std::optional<std::string> attribute(std::string_view name) const;

    /// Sets or replaces an attribute.
    /// @param name Attribute name.
    /// @param value Value to assign.
    DOMLEAF_HOST_API void set_attribute(std::string_view name, std::string_view value) const;

    /// Removes the named attribute if present.
    /// @param name Attribute name.
    DOMLEAF_HOST_API void remove_attribute(std::string_view name) const;

    /// Appends a node as the last child.
    /// @param child Node to insert into this node.
    DOMLEAF_HOST_API void append(const Node& child) const;

    /// Inserts a node before an existing child.
    /// @param child Node to insert into this node.
    /// @param before Child before which to insert the node.
    DOMLEAF_HOST_API void insert_before(const Node& child, const Node& before) const;

    /// Removes this node and its subtree from the document.
    DOMLEAF_HOST_API void remove() const;

    /// Moves keyboard focus to this node if it can receive focus.
    DOMLEAF_HOST_API void focus() const;

    /// Geometry in CSS pixels from the most recent layout.
    /// @return The bounding rectangle in CSS pixels.
    DOMLEAF_HOST_API Rect rect() const;

    /// Current scroll offset in CSS pixels.
    /// @return The horizontal and vertical offsets in CSS pixels.
    DOMLEAF_HOST_API Point scroll_position() const;

    /// Sets the horizontal and vertical scroll offsets in CSS pixels.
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

/// DOM access on the UI thread during an event or update_dom callback. The document and its nodes expire when that callback returns. Queries return snapshots; new nodes do not compile bindings. Imperative changes do not write the model and may be overwritten by a binding refresh.
class Document {
public:
    /// Finds the first match for a CSS selector.
    /// @param selector CSS selector to match.
    /// @return The first matching node, or an empty optional if there is no match.
    DOMLEAF_HOST_API std::optional<Node> query_selector(std::string_view selector) const;

    /// Collects matches for a CSS selector in document order.
    /// @param selector CSS selector to match.
    /// @return A snapshot of the matching handles, empty when there are no matches.
    DOMLEAF_HOST_API std::vector<Node> query_selector_all(std::string_view selector) const;

    /// Creates a detached element. Insert it before the callback returns to keep it.
    /// @param tag HTML tag name.
    /// @return The detached element in this document.
    DOMLEAF_HOST_API Node create_element(std::string_view tag) const;

    /// Creates a detached text node. Insert it before the callback returns to keep it.
    /// @param text Literal text for the new node.
    /// @return The detached text node in this document.
    DOMLEAF_HOST_API Node create_text(std::string_view text) const;

    /// Clears keyboard focus in the document.
    DOMLEAF_HOST_API void clear_focus() const;

    /// Current scroll offset in CSS pixels.
    /// @return Viewport coordinates in CSS pixels.
    DOMLEAF_HOST_API Point scroll_position() const;

    /// Sets the horizontal and vertical scroll offsets in CSS pixels.
    /// @param x Horizontal scroll offset in CSS pixels.
    /// @param y Vertical scroll offset in CSS pixels.
    DOMLEAF_HOST_API void scroll_to(double x, double y) const;

private:
    friend class DomEvent;
    friend class detail::DomAccess;
    explicit Document(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
};

/// Device category reported for a pointer event.
enum class PointerType : std::uint32_t {
    /// No value is set.
    none,

    /// Input from a mouse.
    mouse,

    /// Input from a pen.
    pen,

    /// Input from a touch surface.
    touch
};

/// Units for wheel deltas.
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

/// Modifier keys and lock states recorded for the event.
enum class EventModifiers : std::uint32_t {
    /// No value is set.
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

/// A copied event snapshot. Document and nodes are usable only on the UI thread during the handler. Coordinates are CSS pixels; unrelated fields are empty or zero.
class DomEvent {
public:

    std::string type, ///< DOM event name.
                key, ///< Logical key value.
                code, ///< Physical key code.
                text, ///< Text supplied by the input event.
                value; ///< Value reported by the event.

    /// Identifier of the pointer that produced the event.
    std::uint64_t pointer_id = 0;

    /// Modifier and lock states at dispatch.
    EventModifiers modifiers{};

    /// Keyboard location, distinguishing left, right and keypad keys where available.
    KeyboardLocation location{};

    /// Device category reported for a pointer event.
    PointerType pointer_type{};

    /// Bit mask of pressed pointer buttons.
    MouseButtons buttons{};

    /// Units used for wheel deltas.
    ScrollDeltaMode delta_mode{};

    /// Button associated with this event.
    MouseButton button = MouseButton::none;

    double client_x = 0, ///< Horizontal pointer coordinate in CSS pixels relative to the viewport.
           client_y = 0, ///< Vertical pointer coordinate in CSS pixels relative to the viewport.
           page_x = 0, ///< Horizontal pointer coordinate in CSS pixels relative to the page.
           page_y = 0, ///< Vertical pointer coordinate in CSS pixels relative to the page.
           screen_x = 0, ///< Horizontal pointer coordinate in CSS pixels relative to the screen.
           screen_y = 0; ///< Vertical pointer coordinate in CSS pixels relative to the screen.

    double offset_x = 0, ///< Horizontal pointer coordinate in CSS pixels relative to the target.
           offset_y = 0, ///< Vertical pointer coordinate in CSS pixels relative to the target.
           delta_x = 0, ///< Horizontal wheel movement in the units given by delta_mode.
           delta_y = 0; ///< Vertical wheel movement in the units given by delta_mode.

    double pressure = 0, ///< Normalized pointer pressure.
           tangential_pressure = 0, ///< Normalized tangential pointer pressure.
           tilt_x = 0, ///< Pen tilt about the horizontal axis in degrees.
           tilt_y = 0, ///< Pen tilt about the vertical axis in degrees.
           twist = 0, ///< Rotation about the pen axis in degrees.
           altitude = 0, ///< Pen altitude angle in radians.
           azimuth = 0; ///< Pen azimuth angle in radians.

    bool cancelable = false, ///< Whether a handler can suppress the default action.
         repeat = false, ///< Whether this key event is a repeat.
         is_composing = false, ///< Whether the event occurred during text composition.
         is_primary = false; ///< Whether this is the primary pointer for its device type.

    /// Document available for the duration of the handler.
    /// @return A callback-scoped document.
    DOMLEAF_HOST_API Document document() const;

    /// Original event target.
    /// @return A callback-scoped node.
    DOMLEAF_HOST_API Node target() const;

    /// Node whose handler is running.
    /// @return A callback-scoped node.
    DOMLEAF_HOST_API Node current_target() const;

    /// Whether the default action has been suppressed.
    /// @return True when the event's default action is prevented.
    DOMLEAF_HOST_API bool default_prevented() const;

    /// Prevents a cancelable event's default action. Has no effect for noncancelable events.
    /// @throws Error The handler has returned or this is not the UI thread.
    DOMLEAF_HOST_API void prevent_default() const;

private:
    friend class detail::DomAccess;
    explicit DomEvent(std::shared_ptr<detail::DomScope> scope);
    std::shared_ptr<detail::DomScope> scope_;
    std::uint64_t target_ = 0, current_target_ = 0;
};

}
