#ifndef ENGINE_H
#define ENGINE_H

#include <stddef.h>
#include <stdint.h>

/*
 * Document engine C ABI version 3.
 *
 * Threads. An Engine and everything created through it belong to the thread
 * that called engine_new. A call from another thread returns
 * ENGINE_STATUS_WRONG_THREAD and changes nothing.
 *
 * Status. Functions that return EngineStatus leave a UTF-8 message in
 * thread-local storage on failure; engine_last_error_message returns an owned
 * copy and the next status-returning call on that thread replaces or clears
 * it. A failing function leaves its output storage unchanged. After
 * ENGINE_STATUS_PANIC only engine_free may be called on that engine.
 *
 * Handles. Handles are nonzero 64-bit values that identify their engine,
 * kind, slot and generation. Zero means "no handle" where a parameter is
 * optional and is rejected with ENGINE_STATUS_INVALID_HANDLE elsewhere. A
 * handle of a destroyed object reports ENGINE_STATUS_DESTROYED_HANDLE or, once
 * its slot was reused, ENGINE_STATUS_STALE_HANDLE.
 *
 * Strings. EngineStringView holds borrowed UTF-8 bytes without a terminator,
 * valid only for the call. A null pointer with length zero is an empty or
 * absent string.
 *
 * Memory. EngineBytes and returned arrays are owned by the library. Release
 * each with its matching free function exactly once; a zeroed value is a valid
 * empty result and may be freed.
 *
 * Evolution. Structures passed by pointer begin with a uint32_t size that the
 * caller sets to sizeof the structure it was compiled with; the library uses
 * defaults for fields beyond that size, so new fields are appended only.
 * Structures passed by value and returned structures never change within an
 * ABI version. A change that breaks either rule increments ENGINE_ABI_VERSION.
 */

#ifdef __cplusplus
extern "C" {
#endif

#define ENGINE_ABI_VERSION 3u

typedef uint32_t EngineStatus;

#define ENGINE_STATUS_OK 0u
#define ENGINE_STATUS_INVALID_ARGUMENT 1u
#define ENGINE_STATUS_WRONG_THREAD 2u
#define ENGINE_STATUS_INVALID_HANDLE 3u
#define ENGINE_STATUS_STALE_HANDLE 4u
#define ENGINE_STATUS_FOREIGN_HANDLE 5u
#define ENGINE_STATUS_CROSS_DOCUMENT_HANDLE 6u
#define ENGINE_STATUS_DESTROYED_HANDLE 7u
#define ENGINE_STATUS_INVALID_MUTATION 8u
#define ENGINE_STATUS_UNSUPPORTED_RESOURCE_SCHEME 9u
#define ENGINE_STATUS_RESOURCE_LIMIT 10u
#define ENGINE_STATUS_UNRESOLVED_DOCUMENT 11u
#define ENGINE_STATUS_DOCUMENT_FAILURE 12u
#define ENGINE_STATUS_ADAPTER_UNAVAILABLE 13u
#define ENGINE_STATUS_DEVICE_CREATION 14u
#define ENGINE_STATUS_GPU_EXECUTION 15u
#define ENGINE_STATUS_GPU_READBACK 16u
#define ENGINE_STATUS_DEVICE_LOST 17u
#define ENGINE_STATUS_UNSUPPORTED_OPERATION 18u
#define ENGINE_STATUS_PANIC 19u
#define ENGINE_STATUS_NO_FRAME 20u

#define ENGINE_POWER_LOW 0u
#define ENGINE_POWER_HIGH 1u

#define ENGINE_COLOR_LIGHT 0u
#define ENGINE_COLOR_DARK 1u

#define ENGINE_RESOURCE_AUTHOR_STYLESHEET 0u
#define ENGINE_RESOURCE_RASTER_IMAGE 1u
#define ENGINE_RESOURCE_SVG_DOCUMENT 2u
#define ENGINE_RESOURCE_FONT 3u

#define ENGINE_INPUT_POINTER_MOVE 0u
#define ENGINE_INPUT_POINTER_DOWN 1u
#define ENGINE_INPUT_POINTER_UP 2u
#define ENGINE_INPUT_POINTER_CANCEL 3u
#define ENGINE_INPUT_POINTER_LEAVE 4u
#define ENGINE_INPUT_WHEEL 5u
#define ENGINE_INPUT_KEY_DOWN 6u
#define ENGINE_INPUT_KEY_UP 7u
#define ENGINE_INPUT_TEXT 8u
#define ENGINE_INPUT_IME_PREEDIT 9u
#define ENGINE_INPUT_IME_COMMIT 10u
#define ENGINE_INPUT_IME_CANCEL 11u
#define ENGINE_INPUT_FOCUS_GAINED 12u
#define ENGINE_INPUT_FOCUS_LOST 13u

#define ENGINE_POINTER_MOUSE 0u
#define ENGINE_POINTER_TOUCH 1u
#define ENGINE_POINTER_PEN 2u

#define ENGINE_POINTER_BUTTON_PRIMARY 0u
#define ENGINE_POINTER_BUTTON_SECONDARY 1u
#define ENGINE_POINTER_BUTTON_AUXILIARY 2u
#define ENGINE_POINTER_BUTTON_BACK 3u
#define ENGINE_POINTER_BUTTON_FORWARD 4u

#define ENGINE_POINTER_BUTTONS_PRIMARY (1u << 0)
#define ENGINE_POINTER_BUTTONS_SECONDARY (1u << 1)
#define ENGINE_POINTER_BUTTONS_AUXILIARY (1u << 2)
#define ENGINE_POINTER_BUTTONS_BACK (1u << 3)
#define ENGINE_POINTER_BUTTONS_FORWARD (1u << 4)

#define ENGINE_MODIFIER_SHIFT (1u << 0)
#define ENGINE_MODIFIER_CONTROL (1u << 1)
#define ENGINE_MODIFIER_ALT (1u << 2)
#define ENGINE_MODIFIER_META (1u << 3)

#define ENGINE_KEY_UNIDENTIFIED 0u
#define ENGINE_KEY_NAMED 1u
#define ENGINE_KEY_CHARACTER 2u

#define ENGINE_NAMED_KEY_ALT 0u
#define ENGINE_NAMED_KEY_ARROW_DOWN 1u
#define ENGINE_NAMED_KEY_ARROW_LEFT 2u
#define ENGINE_NAMED_KEY_ARROW_RIGHT 3u
#define ENGINE_NAMED_KEY_ARROW_UP 4u
#define ENGINE_NAMED_KEY_BACKSPACE 5u
#define ENGINE_NAMED_KEY_CONTROL 6u
#define ENGINE_NAMED_KEY_DELETE 7u
#define ENGINE_NAMED_KEY_END 8u
#define ENGINE_NAMED_KEY_ENTER 9u
#define ENGINE_NAMED_KEY_ESCAPE 10u
#define ENGINE_NAMED_KEY_HOME 11u
#define ENGINE_NAMED_KEY_INSERT 12u
#define ENGINE_NAMED_KEY_META 13u
#define ENGINE_NAMED_KEY_PAGE_DOWN 14u
#define ENGINE_NAMED_KEY_PAGE_UP 15u
#define ENGINE_NAMED_KEY_SHIFT 16u
#define ENGINE_NAMED_KEY_SPACE 17u
#define ENGINE_NAMED_KEY_TAB 18u

#define ENGINE_KEY_LOCATION_STANDARD 0u
#define ENGINE_KEY_LOCATION_LEFT 1u
#define ENGINE_KEY_LOCATION_RIGHT 2u
#define ENGINE_KEY_LOCATION_NUMPAD 3u

#define ENGINE_UI_EVENT_CLICK 0u
#define ENGINE_UI_EVENT_INPUT 1u
#define ENGINE_UI_EVENT_FOCUS 2u
#define ENGINE_UI_EVENT_BLUR 3u

#define ENGINE_UI_DATA_NONE 0u
#define ENGINE_UI_DATA_TEXT 1u

#define ENGINE_DIAGNOSTIC_INFORMATION 0u
#define ENGINE_DIAGNOSTIC_WARNING 1u

#define ENGINE_DIAGNOSTIC_RENDERER_INITIALIZED 0u
#define ENGINE_DIAGNOSTIC_MISSING_RESOURCE 1u
#define ENGINE_DIAGNOSTIC_CAPABILITY_UNAVAILABLE 2u
#define ENGINE_DIAGNOSTIC_DEVICE_LOST 3u
#define ENGINE_DIAGNOSTIC_BINDING_ERROR 4u

#define ENGINE_NODE_DOCUMENT 0u
#define ENGINE_NODE_ELEMENT 1u
#define ENGINE_NODE_ANONYMOUS_BLOCK 2u
#define ENGINE_NODE_TEXT 3u
#define ENGINE_NODE_COMMENT 4u

typedef struct Engine Engine;

typedef struct EngineBytes {
    uint8_t *data;
    size_t length;
} EngineBytes;

typedef struct EngineOptions {
    uint32_t size;
    uint32_t power_preference;
} EngineOptions;

typedef struct EngineStringView {
    const uint8_t *data;
    size_t length;
} EngineStringView;

typedef struct EngineDocumentSource {
    EngineStringView html;
    const EngineStringView *author_css;
    size_t author_css_length;
    EngineStringView base_resource_uri;
} EngineDocumentSource;

/* Logical CSS pixels; physical size is round(logical * scale_factor). */
typedef struct EngineViewport {
    double width;
    double height;
    double scale_factor;
    uint32_t color_scheme;
} EngineViewport;

typedef struct EnginePoint {
    double x;
    double y;
} EnginePoint;

typedef struct EngineRect {
    double x;
    double y;
    double width;
    double height;
} EngineRect;

typedef struct EngineHandleArray {
    uint64_t *data;
    size_t length;
} EngineHandleArray;

typedef struct EngineNodeAttribute {
    EngineBytes name;
    EngineBytes value;
} EngineNodeAttribute;

typedef struct EngineNodeSnapshot {
    uint32_t kind;
    EngineBytes name;
    EngineBytes text;
    EngineNodeAttribute *attributes;
    size_t attributes_length;
    EngineHandleArray children;
} EngineNodeSnapshot;

typedef struct EngineResourceSource {
    EngineStringView uri;
    uint32_t kind;
    const uint8_t *data;
    size_t length;
} EngineResourceSource;

typedef struct EngineRenderResult {
    uint32_t width;
    uint32_t height;
} EngineRenderResult;

typedef struct EngineReadback {
    uint32_t width;
    uint32_t height;
    EngineBytes pixels;
} EngineReadback;

/* Fields that the event kind does not use are ignored; zero them. */
typedef struct EngineInputEvent {
    uint32_t kind;
    uint64_t pointer_id;
    uint32_t pointer_kind;
    uint8_t is_primary;
    EnginePoint position;
    uint32_t button;
    uint32_t buttons;
    uint32_t modifiers;
    double delta_x;
    double delta_y;
    uint32_t key_kind;
    uint32_t named_key;
    EngineStringView key_text;
    EngineStringView physical_key;
    uint32_t key_location;
    uint8_t repeat;
    EngineStringView text;
    uint8_t has_ime_selection;
    size_t ime_selection_start;
    size_t ime_selection_end;
} EngineInputEvent;

typedef struct EngineUiEvent {
    uint64_t target;
    uint32_t kind;
    uint32_t data_kind;
    EngineBytes text;
} EngineUiEvent;

typedef struct EngineUiEventArray {
    EngineUiEvent *data;
    size_t length;
} EngineUiEventArray;

typedef struct EngineDiagnosticContext {
    EngineBytes key;
    EngineBytes value;
} EngineDiagnosticContext;

typedef struct EngineDiagnostic {
    uint32_t code;
    uint32_t severity;
    uint64_t document;
    uint64_t node;
    EngineBytes message;
    EngineDiagnosticContext *context;
    size_t context_length;
} EngineDiagnostic;

typedef struct EngineDiagnosticArray {
    EngineDiagnostic *data;
    size_t length;
} EngineDiagnosticArray;

/* Returns ENGINE_ABI_VERSION of the loaded library. */
uint32_t engine_abi_version(void);
/* Returns the message of the last failed call on this thread; free with engine_bytes_free. */
EngineBytes engine_last_error_message(void);
void engine_bytes_free(EngineBytes bytes);
void engine_handles_free(EngineHandleArray handles);

/* Creates an engine bound to the calling thread. Free it with engine_free on that thread. */
EngineStatus engine_new(const EngineOptions *options, Engine **output);
/* Frees an engine and everything it owns. A null engine is accepted. */
EngineStatus engine_free(Engine *engine);

/* Parses HTML and author stylesheets. A non-empty base_resource_uri must use the memory: scheme.
 * Author stylesheets are inserted as <style> elements at the end of <head>. */
EngineStatus engine_document_create(
    Engine *engine,
    EngineDocumentSource source,
    EngineViewport viewport,
    uint64_t *output);
/* Destroys a document; its node handles become invalid. */
EngineStatus engine_document_destroy(Engine *engine, uint64_t document);
/* Replaces the content; the document handle stays valid, its node handles become stale. */
EngineStatus engine_document_replace_source(
    Engine *engine,
    uint64_t document,
    EngineDocumentSource source);
/* Writes the first element with the id, or 0 when there is none. */
EngineStatus engine_document_find_element_by_id(
    Engine *engine,
    uint64_t document,
    EngineStringView id,
    uint64_t *output);
EngineStatus engine_document_root(Engine *engine, uint64_t document, uint64_t *output);
/* Copies a node. For <template> the children are those of its template content.
 * Free the whole snapshot with engine_node_snapshot_free. */
EngineStatus engine_node_snapshot(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineNodeSnapshot *output);
void engine_node_snapshot_free(EngineNodeSnapshot snapshot);
/* Creates a detached element in the HTML namespace. */
EngineStatus engine_node_create_element(
    Engine *engine,
    uint64_t document,
    EngineStringView name,
    uint64_t *output);
/* Creates a detached text node. */
EngineStatus engine_node_create_text(
    Engine *engine,
    uint64_t document,
    EngineStringView text,
    uint64_t *output);
/* Appends a detached node to an element; ENGINE_STATUS_INVALID_MUTATION if it has a parent
 * or the insertion would create a cycle. */
EngineStatus engine_node_append(Engine *engine, uint64_t document, uint64_t parent, uint64_t child);
/* Inserts a detached node before an anchor whose parent is an element. */
EngineStatus engine_node_insert_before(
    Engine *engine,
    uint64_t document,
    uint64_t anchor,
    uint64_t node);
/* Moves an attached node under new_parent, before `before`, or to the end when before is 0.
 * Handles in the moved subtree stay valid. */
EngineStatus engine_node_move(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    uint64_t new_parent,
    uint64_t before);
/* Removes and destroys a node and its subtree, attached or not. The document node cannot be
 * removed. */
EngineStatus engine_node_remove(Engine *engine, uint64_t document, uint64_t node);
EngineStatus engine_node_set_attribute(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineStringView name,
    EngineStringView value);
EngineStatus engine_node_remove_attribute(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineStringView name);
/* Sets the data of a text node, or replaces every child of an element with one text node
 * (none for empty text). Handles of replaced children are destroyed. */
EngineStatus engine_node_replace_text(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineStringView text);
EngineStatus engine_document_set_viewport(
    Engine *engine,
    uint64_t document,
    EngineViewport viewport);
/* Applies pending style, layout and resource changes. Geometry, hit testing, rendering and
 * input require a resolved document; any mutation, input or resource change unresolves it. */
EngineStatus engine_document_resolve(
    Engine *engine,
    uint64_t document,
    uint64_t animation_time_nanoseconds);
/* Writes 1 while animations, transitions or smooth scrolls need further frames. */
EngineStatus engine_document_is_animating(Engine *engine, uint64_t document, uint8_t *output);
/* Border box in document coordinates. */
EngineStatus engine_node_border_box(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineRect *output);
/* Padding box of the node or its nearest scroll container ancestor (overflow auto, scroll or
 * hidden on either axis), or the viewport, in document coordinates. */
EngineStatus engine_node_scrollport(
    Engine *engine,
    uint64_t document,
    uint64_t node,
    EngineRect *output);
/* Nodes under a document-coordinate point, topmost first; free with engine_handles_free. */
EngineStatus engine_document_hit_test(
    Engine *engine,
    uint64_t document,
    EnginePoint point,
    EngineHandleArray *output);

/* Registers bytes under a memory: URI. Open requests of documents for that URI complete. */
EngineStatus engine_resource_register(
    Engine *engine,
    EngineResourceSource source,
    uint64_t *output);
/* Replaces a resource and reloads it where documents reference it from src or href. Decoded
 * images and fonts may stay cached (ENGINE_DIAGNOSTIC_CAPABILITY_UNAVAILABLE). */
EngineStatus engine_resource_replace(
    Engine *engine,
    uint64_t resource,
    EngineResourceSource source);
EngineStatus engine_resource_remove(Engine *engine, uint64_t resource);

/* Offscreen render targets use physical pixels and Direct3D 12. */
EngineStatus engine_render_target_create(
    Engine *engine,
    uint32_t width,
    uint32_t height,
    uint64_t *output);
EngineStatus engine_render_target_resize(
    Engine *engine,
    uint64_t target,
    uint32_t width,
    uint32_t height);
EngineStatus engine_render_target_destroy(Engine *engine, uint64_t target);
/* Creates a presentation surface for a Win32 HWND, which must outlive the surface. */
EngineStatus engine_surface_create_win32(
    Engine *engine,
    void *window,
    uint32_t width,
    uint32_t height,
    uint64_t *output);
EngineStatus engine_surface_resize(
    Engine *engine,
    uint64_t surface,
    uint32_t width,
    uint32_t height);
EngineStatus engine_surface_destroy(Engine *engine, uint64_t surface);
/* Renders and presents a resolved document. Returns ENGINE_STATUS_NO_FRAME when the window
 * has no frame, for example while minimized; render again on the next paint. A lost GPU
 * device is recreated transparently and reported as ENGINE_DIAGNOSTIC_DEVICE_LOST. */
EngineStatus engine_surface_render(
    Engine *engine,
    uint64_t document,
    uint64_t surface,
    EngineRenderResult *output);
EngineStatus engine_render(
    Engine *engine,
    uint64_t document,
    uint64_t target,
    EngineRenderResult *output);
/* Waits for the last frame and copies tightly packed premultiplied RGBA8 pixels. */
EngineStatus engine_render_target_readback_rgba8(
    Engine *engine,
    uint64_t target,
    EngineReadback *output);
void engine_readback_free(EngineReadback readback);

/* Sends one input event in document coordinates to a resolved document. */
EngineStatus engine_input_dispatch(Engine *engine, uint64_t document, EngineInputEvent event);
EngineStatus engine_ui_events_drain(Engine *engine, EngineUiEventArray *output);
void engine_ui_events_free(EngineUiEventArray events);
EngineStatus engine_diagnostics_drain(Engine *engine, EngineDiagnosticArray *output);
void engine_diagnostics_free(EngineDiagnosticArray diagnostics);

#ifdef __cplusplus
}
#endif

#endif
