#ifndef DOMLEAF_H
#define DOMLEAF_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Shows HTML pages in windows and binds them to application objects.
 *
 * The engine belongs to the thread that calls domleaf_new; domleaf_run and domleaf_free must come
 * from that thread. domleaf_quit stops acceptance immediately on the engine thread.
 * domleaf_model_changed and domleaf_wake may queue work from another thread while the engine lives.
 *
 * Text is UTF-8 without a terminator. Objects are nonzero ids chosen by the application; the
 * engine counts its references to them with retain and release. All supplied pointers must be
 * valid for the indicated operation and lengths must describe readable or writable memory.
 * A view may have a null data pointer only when its length is zero. */

#define DOMLEAF_ABI_VERSION 8u

typedef uint32_t DomleafStatus;

#define DOMLEAF_STATUS_OK 0u
#define DOMLEAF_STATUS_INVALID_ARGUMENT 1u
#define DOMLEAF_STATUS_WRONG_THREAD 2u
#define DOMLEAF_STATUS_INVALID_STATE 3u
#define DOMLEAF_STATUS_DISPOSED 4u
#define DOMLEAF_STATUS_UNSUPPORTED 5u
#define DOMLEAF_STATUS_UNSUPPORTED_OPTION 6u
#define DOMLEAF_STATUS_ACCESS_DENIED 7u
#define DOMLEAF_STATUS_NOT_FOUND 8u
#define DOMLEAF_STATUS_ALREADY_EXISTS 9u
#define DOMLEAF_STATUS_IO_FAILURE 10u
#define DOMLEAF_STATUS_PLATFORM_FAILURE 11u
#define DOMLEAF_STATUS_ABI_MISMATCH 12u
#define DOMLEAF_STATUS_INTERNAL_FAILURE 13u

#define DOMLEAF_VALUE_NULL 0u
#define DOMLEAF_VALUE_BOOL 1u
#define DOMLEAF_VALUE_INT 2u
#define DOMLEAF_VALUE_FLOAT 3u
#define DOMLEAF_VALUE_TEXT 4u
#define DOMLEAF_VALUE_OBJECT 5u

#define DOMLEAF_CHROME_NATIVE 0u
/* No system frame; the page draws the title bar. Elements with data-window-drag move the
 * window and maximize or restore it on a double click, and
 * data-window-action="minimize|maximize|close" acts on it when clicked. */
#define DOMLEAF_CHROME_CUSTOM 1u

typedef struct Domleaf Domleaf;
typedef struct DomleafDocument DomleafDocument;

typedef struct DomleafBytes {
    uint8_t *data;
    size_t length;
} DomleafBytes;

typedef struct DomleafStringView {
    const uint8_t *data;
    size_t length;
} DomleafStringView;

/* Only the field selected by kind is meaningful. Values passed into callbacks are borrowed
 * for that callback. Object values returned by successful callbacks transfer one reference
 * to the engine; it eventually calls release. */
typedef struct DomleafValue {
    uint32_t kind;
    uint8_t boolean;
    int64_t integer;
    double number;
    DomleafStringView text;
    uint64_t object;
} DomleafValue;

typedef struct DomleafAttribute {
    DomleafStringView name;
    DomleafStringView value;
} DomleafAttribute;

typedef struct DomleafNodes {
    uint64_t *data;
    size_t length;
} DomleafNodes;

typedef struct DomleafPoint { double x, y; } DomleafPoint;
typedef struct DomleafRect { double x, y, width, height; } DomleafRect;

/* Snapshot of the dispatched event. Only default_prevented is written back by the host;
 * it takes effect only when cancelable is nonzero. Strings are borrowed for the callback.
 * Modifiers: Shift=1, Control=2, Alt=4, Meta=8, CapsLock=16, NumLock=32, AltGraph=64.
 * Pointer type: none=0, mouse=1, pen=2, touch=3. Delta mode: pixels=0, lines=1.
 * Coordinates and geometry use CSS pixels; fields unrelated to this event are zero/empty. */
typedef struct DomleafEvent {
    DomleafStringView type, key, code, text, value;
    uint64_t target, current_target, pointer_id;
    uint32_t modifiers, location, pointer_type, buttons, delta_mode;
    int32_t button;
    double client_x, client_y, page_x, page_y, screen_x, screen_y, offset_x, offset_y;
    double delta_x, delta_y, pressure, tangential_pressure, tilt_x, tilt_y, twist, altitude, azimuth;
    uint8_t cancelable, default_prevented, repeat, is_composing, is_primary;
} DomleafEvent;

/* Functions through which the engine reaches the application; every function pointer is required.
 * Callbacks and user_data must remain valid until domleaf_free returns. Callbacks run on the
 * engine thread during domleaf_run; release also runs during domleaf_free for queued roots.
 * Callbacks do not nest. Queueing operations may be called from them; domleaf_dom_* operations
 * may also use the document supplied to execute/update_dom during that callback only.
 * They must not unwind or throw across the ABI. Functions returning uint8_t return 1
 * on success and 0 on failure, after which the engine calls error_message. Text and bytes a
 * callback returns stay valid until the next callback. */
typedef struct DomleafHostCallbacks {
    void *user_data;
    uint8_t (*get_property)(void *user_data, uint64_t object, DomleafStringView name, DomleafValue *result);
    uint8_t (*set_property)(void *user_data, uint64_t object, DomleafStringView name, const DomleafValue *value);
    uint8_t (*can_execute)(void *user_data, uint64_t command, const DomleafValue *parameter, uint8_t *result);
    /* event/document are both null for execution without an event context. */
    uint8_t (*execute)(void *user_data, uint64_t command, const DomleafValue *parameter, DomleafEvent *event, DomleafDocument *document);
    uint8_t (*convert)(void *user_data, DomleafStringView converter, const DomleafValue *value, DomleafValue *result);
    /* Writes the item count, or -1 when the object is not a collection. */
    uint8_t (*list_length)(void *user_data, uint64_t object, int64_t *result);
    uint8_t (*list_item)(void *user_data, uint64_t object, uint64_t index, DomleafValue *result);
    uint8_t (*display)(void *user_data, uint64_t object, DomleafStringView *result);
    uint8_t (*equals)(void *user_data, uint64_t left, uint64_t right, uint8_t *result);
    /* Writes the component model, or a null value when no factory exists for the tag. */
    uint8_t (*create_component)(void *user_data, DomleafStringView tag, const DomleafAttribute *attributes, size_t attributes_length, DomleafValue *result);
    void (*retain)(void *user_data, uint64_t object);
    void (*release)(void *user_data, uint64_t object);
    void (*error_message)(void *user_data, DomleafStringView *message);
    /* Supplies a file a page refers to; found = 0 when the application has none. */
    uint8_t (*load_resource)(void *user_data, DomleafStringView uri, DomleafStringView *bytes, uint8_t *found);
    /* Reports a problem of a page: a binding that failed or a file that did not load. */
    void (*report)(void *user_data, DomleafStringView problem);
    /* Runs on the engine thread after domleaf_wake. */
    void (*dispatch_posted)(void *user_data);
    /* Reports a window that was closed by the user, the page or domleaf_window_close, or that
     * could not be opened. */
    void (*window_closed)(void *user_data, uint64_t window);
    /* Completes a queued DOM operation. A null document means the window has closed;
     * release the request's callback without invoking it. */
    void (*update_dom)(void *user_data, uint64_t request, DomleafDocument *document);
} DomleafHostCallbacks;

/* Sizes are CSS pixels. icon_path names an .ico file or is empty. */
typedef struct DomleafWindowOptions {
    DomleafStringView title;
    int32_t width;
    int32_t height;
    int32_t min_width;
    int32_t min_height;
    uint32_t chrome;
    uint8_t resizable;
    uint8_t maximized;
    DomleafStringView icon_path;
} DomleafWindowOptions;

uint32_t domleaf_abi_version(void);

#define DOMLEAF_OPERATION_SUCCEEDED 1u
#define DOMLEAF_OPERATION_CANCELED 2u
#define DOMLEAF_OPERATION_FAILED 3u
#define DOMLEAF_CANCEL_REQUESTED 1u
#define DOMLEAF_CANCEL_OWNER_CLOSED 2u
#define DOMLEAF_CANCEL_APPLICATION_STOPPING 3u

typedef struct DomleafOperationResult {
    uint32_t outcome, reason, error;
    DomleafStringView message;
    const void *value;
} DomleafOperationResult;

typedef struct DomleafCompletion {
    void *context;
    void (*complete)(void *context, uint64_t operation, const DomleafOperationResult *result);
    void (*release)(void *context);
} DomleafCompletion;

typedef uint32_t DomleafCapability;
#define DOMLEAF_OPEN_FILE 0u
#define DOMLEAF_OPEN_FILES 1u
#define DOMLEAF_OPEN_FOLDER 2u
#define DOMLEAF_OPEN_FOLDERS 3u
#define DOMLEAF_SAVE_FILE 4u
#define DOMLEAF_MESSAGE_DIALOG 5u
#define DOMLEAF_READ_STORAGE 6u
#define DOMLEAF_WRITE_STORAGE 7u
#define DOMLEAF_OPEN_URI 8u
#define DOMLEAF_OPEN_ITEM 9u
#define DOMLEAF_REVEAL_ITEM 10u
#define DOMLEAF_CLIPBOARD_TEXT 11u
#define DOMLEAF_THEME 12u
#define DOMLEAF_REDUCED_MOTION 13u

typedef struct DomleafCapabilities {
    uint64_t available;
    uint8_t can_disable_overwrite_confirmation;
} DomleafCapabilities;

/* Submit on the engine thread. Both callbacks are required. On rejection *operation is zero
 * and the caller owns context. Acceptance transfers context and yields a nonzero ID.
 * On a later engine turn, or during shutdown, complete runs once on the engine thread,
 * then release runs once. The result and its payload are borrowed until complete returns.
 * For a successful query value points to DomleafCapabilities. Bit N corresponds to capability N. */
DomleafStatus domleaf_get_capabilities(Domleaf *engine, DomleafCompletion callbacks, uint64_t *operation);
/* Any-thread submission. A successful completion is invoked on the engine thread, never
 * inline on the submit stack. Another thread can complete and release context before return. */
DomleafStatus domleaf_dispatch(Domleaf *engine, DomleafCompletion callbacks, uint64_t *operation);
/* Any thread may request cancellation while the engine lives. A late cancellation is harmless. */
DomleafStatus domleaf_operation_cancel(Domleaf *engine, uint64_t operation);
/* Returns the message of the last failed call on this thread; free with domleaf_bytes_free. */
DomleafBytes domleaf_last_error_message(void);
void domleaf_bytes_free(DomleafBytes bytes);

/* A process can create one engine. The callback table is copied; its storage need only remain
 * valid for this call. On failure output is unchanged. */
DomleafStatus domleaf_new(const DomleafHostCallbacks *callbacks, Domleaf **output);
/* Accepts null. Otherwise call only after domleaf_run and all other engine calls have returned,
 * never from a callback. No concurrent or subsequent call may use the freed engine.
 * Callback state must still be available while pending root references are released. */
DomleafStatus domleaf_free(Domleaf *engine);

/* Opens a window that shows the page bound to root; root = 0 shows the page unbound. uri is the
 * address of the page, against which its references resolve. A successful call takes over one
 * reference to root; after a failure the caller keeps it. The window appears once domleaf_run
 * processes the request. */
DomleafStatus domleaf_window_open(
    Domleaf *engine,
    DomleafStringView html,
    DomleafStringView uri,
    uint64_t root,
    const DomleafWindowOptions *options,
    uint64_t *output);
DomleafStatus domleaf_window_close(Domleaf *engine, uint64_t window);

/* Submit on the UI thread for an open owner. Both operations follow DomleafCompletion
 * ownership. On successful read, value is null for no plain text, otherwise it points
 * to a borrowed DomleafStringView (possibly empty). Write success has no payload.
 * Input text is copied before returning; embedded NUL is invalid. */
DomleafStatus domleaf_clipboard_get_text(Domleaf *engine, uint64_t owner, DomleafCompletion callbacks, uint64_t *operation);
DomleafStatus domleaf_clipboard_set_text(Domleaf *engine, uint64_t owner, DomleafStringView text, DomleafCompletion callbacks, uint64_t *operation);

/* Runs once until every window is closed and queued requests are processed, or domleaf_quit
 * is called. Returns if no windows or requests remain, including on an empty start. */
DomleafStatus domleaf_run(Domleaf *engine);
/* Ends the event loop; the windows still open close without window_closed. */
DomleafStatus domleaf_quit(Domleaf *engine);

/* Reports a changed property; an empty property means any property or the items of a
 * collection. */
DomleafStatus domleaf_model_changed(Domleaf *engine, uint64_t object, DomleafStringView property);
/* Asks the engine thread to call dispatch_posted. */
DomleafStatus domleaf_wake(Domleaf *engine);

/* Queues a DOM callback on the engine thread. Request ids belong to the host.
 * Requests still pending when the loop ends or the engine is freed are discarded without
 * update_dom; the host must release their callback state. */
DomleafStatus domleaf_window_update_dom(Domleaf *engine, uint64_t window, uint64_t request);

/* Document and node ids are borrowed for the supplying callback and belong to that document.
 * Use only on its engine thread. Never store the document pointer for a later callback.
 * Queries return a snapshot; free nodes with domleaf_nodes_free and bytes with domleaf_bytes_free.
 * Invalid selectors, deleted nodes and invalid tree operations return an error.
 * Imperative changes do not write the model or compile new bindings; a binding refresh may
 * overwrite its own values. Geometry is from the most recent layout.
 * root=0 queries the document; node=0 clears focus or selects viewport scrolling.
 * before=0 appends. Newly created detached nodes are discarded when the callback returns. */
void domleaf_nodes_free(DomleafNodes nodes);
DomleafStatus domleaf_dom_query(DomleafDocument *document, uint64_t root, DomleafStringView selector, uint8_t first_only, DomleafNodes *output);
DomleafStatus domleaf_dom_parent(DomleafDocument *document, uint64_t node, uint64_t *output);
DomleafStatus domleaf_dom_children(DomleafDocument *document, uint64_t node, DomleafNodes *output);
DomleafStatus domleaf_dom_tag(DomleafDocument *document, uint64_t node, DomleafBytes *output);
DomleafStatus domleaf_dom_get_text(DomleafDocument *document, uint64_t node, DomleafBytes *output);
DomleafStatus domleaf_dom_set_text(DomleafDocument *document, uint64_t node, DomleafStringView text);
DomleafStatus domleaf_dom_get_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name, DomleafBytes *output, uint8_t *found);
DomleafStatus domleaf_dom_set_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name, DomleafStringView value);
DomleafStatus domleaf_dom_remove_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name);
DomleafStatus domleaf_dom_create_element(DomleafDocument *document, DomleafStringView name, uint64_t *output);
DomleafStatus domleaf_dom_create_text(DomleafDocument *document, DomleafStringView text, uint64_t *output);
DomleafStatus domleaf_dom_insert(DomleafDocument *document, uint64_t parent, uint64_t child, uint64_t before);
DomleafStatus domleaf_dom_remove(DomleafDocument *document, uint64_t node);
DomleafStatus domleaf_dom_focus(DomleafDocument *document, uint64_t node);
DomleafStatus domleaf_dom_rect(DomleafDocument *document, uint64_t node, DomleafRect *output);
DomleafStatus domleaf_dom_scroll_position(DomleafDocument *document, uint64_t node, DomleafPoint *output);
DomleafStatus domleaf_dom_scroll_to(DomleafDocument *document, uint64_t node, double x, double y);
DomleafStatus domleaf_dom_scroll_into_view(DomleafDocument *document, uint64_t node);

#ifdef __cplusplus
}
#endif

#endif
