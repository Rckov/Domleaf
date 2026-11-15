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
 * from that thread. domleaf_window_open, domleaf_window_close, domleaf_model_changed, domleaf_wake
 * and domleaf_quit only queue work and may come from any thread, also from inside a callback.
 *
 * Text is UTF-8 without a terminator. Objects are nonzero ids chosen by the application; the
 * engine counts its references to them with retain and release. All supplied pointers must be
 * valid for the indicated operation and lengths must describe readable or writable memory.
 * A view may have a null data pointer only when its length is zero. */

#define DOMLEAF_ABI_VERSION 6u

typedef uint32_t DomleafStatus;

#define DOMLEAF_STATUS_OK 0u
#define DOMLEAF_STATUS_INVALID_ARGUMENT 1u
#define DOMLEAF_STATUS_WRONG_THREAD 2u
#define DOMLEAF_STATUS_FAILURE 3u
#define DOMLEAF_STATUS_PANIC 4u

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

/* Functions through which the engine reaches the application; every function pointer is required.
 * Callbacks and user_data must remain valid until domleaf_free returns. Callbacks run on the
 * engine thread during domleaf_run; release also runs during domleaf_free for queued roots.
 * Callbacks do not nest; only the queueing operations listed above may be called from them.
 * They must not unwind or throw across the ABI. Functions returning uint8_t return 1
 * on success and 0 on failure, after which the engine calls error_message. Text and bytes a
 * callback returns stay valid until the next callback. */
typedef struct DomleafHostCallbacks {
    void *user_data;
    uint8_t (*get_property)(void *user_data, uint64_t object, DomleafStringView name, DomleafValue *result);
    uint8_t (*set_property)(void *user_data, uint64_t object, DomleafStringView name, const DomleafValue *value);
    uint8_t (*can_execute)(void *user_data, uint64_t command, const DomleafValue *parameter, uint8_t *result);
    uint8_t (*execute)(void *user_data, uint64_t command, const DomleafValue *parameter);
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

#ifdef __cplusplus
}
#endif

#endif