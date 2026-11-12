#ifndef ENGINE_H
#define ENGINE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Shows HTML pages in windows and binds them to application objects.
 *
 * The engine belongs to the thread that calls engine_new; engine_run and engine_free must come
 * from that thread. engine_window_open, engine_window_close, engine_model_changed, engine_wake
 * and engine_quit only queue work and may come from any thread, also from inside a callback.
 *
 * Text is UTF-8 without a terminator. Objects are nonzero ids chosen by the application; the
 * engine counts its references to them with retain and release. */

#define ENGINE_ABI_VERSION 5u

typedef uint32_t EngineStatus;

#define ENGINE_STATUS_OK 0u
#define ENGINE_STATUS_INVALID_ARGUMENT 1u
#define ENGINE_STATUS_WRONG_THREAD 2u
#define ENGINE_STATUS_FAILURE 3u
#define ENGINE_STATUS_PANIC 4u

#define ENGINE_VALUE_NULL 0u
#define ENGINE_VALUE_BOOL 1u
#define ENGINE_VALUE_INT 2u
#define ENGINE_VALUE_FLOAT 3u
#define ENGINE_VALUE_TEXT 4u
#define ENGINE_VALUE_OBJECT 5u

#define ENGINE_CHROME_NATIVE 0u
/* No system frame; the page draws the title bar. Elements with data-window-drag move the
 * window and maximize or restore it on a double click, and
 * data-window-action="minimize|maximize|close" acts on it when clicked. */
#define ENGINE_CHROME_CUSTOM 1u

typedef struct Engine Engine;

typedef struct EngineBytes {
    uint8_t *data;
    size_t length;
} EngineBytes;

typedef struct EngineStringView {
    const uint8_t *data;
    size_t length;
} EngineStringView;

/* Only the field selected by kind is meaningful. An object value carries one reference. */
typedef struct EngineValue {
    uint32_t kind;
    uint8_t boolean;
    int64_t integer;
    double number;
    EngineStringView text;
    uint64_t object;
} EngineValue;

typedef struct EngineAttribute {
    EngineStringView name;
    EngineStringView value;
} EngineAttribute;

/* Functions through which the engine reaches the application; every one is required. They run
 * on the engine thread during engine_run and never nest. Functions returning uint8_t return 1
 * on success and 0 on failure, after which the engine calls error_message. Text and bytes a
 * callback returns stay valid until the next callback. */
typedef struct EngineHostCallbacks {
    void *user_data;
    uint8_t (*get_property)(void *user_data, uint64_t object, EngineStringView name, EngineValue *result);
    uint8_t (*set_property)(void *user_data, uint64_t object, EngineStringView name, const EngineValue *value);
    uint8_t (*can_execute)(void *user_data, uint64_t command, const EngineValue *parameter, uint8_t *result);
    uint8_t (*execute)(void *user_data, uint64_t command, const EngineValue *parameter);
    uint8_t (*convert)(void *user_data, EngineStringView converter, const EngineValue *value, EngineValue *result);
    /* Writes the item count, or -1 when the object is not a collection. */
    uint8_t (*list_length)(void *user_data, uint64_t object, int64_t *result);
    uint8_t (*list_item)(void *user_data, uint64_t object, uint64_t index, EngineValue *result);
    uint8_t (*display)(void *user_data, uint64_t object, EngineStringView *result);
    uint8_t (*equals)(void *user_data, uint64_t left, uint64_t right, uint8_t *result);
    /* Writes the component model, or a null value when no factory exists for the tag. */
    uint8_t (*create_component)(void *user_data, EngineStringView tag, const EngineAttribute *attributes, size_t attributes_length, EngineValue *result);
    void (*retain)(void *user_data, uint64_t object);
    void (*release)(void *user_data, uint64_t object);
    void (*error_message)(void *user_data, EngineStringView *message);
    /* Supplies a file a page refers to; found = 0 when the application has none. */
    uint8_t (*load_resource)(void *user_data, EngineStringView uri, EngineStringView *bytes, uint8_t *found);
    /* Reports a problem of a page: a binding that failed or a file that did not load. */
    void (*report)(void *user_data, EngineStringView problem);
    /* Runs on the engine thread after engine_wake. */
    void (*dispatch_posted)(void *user_data);
    /* Reports a window that was closed by the user, the page or engine_window_close, or that
     * could not be opened. */
    void (*window_closed)(void *user_data, uint64_t window);
} EngineHostCallbacks;

/* Sizes are CSS pixels. icon_path names an .ico file or is empty. */
typedef struct EngineWindowOptions {
    EngineStringView title;
    int32_t width;
    int32_t height;
    int32_t min_width;
    int32_t min_height;
    uint32_t chrome;
    uint8_t resizable;
    uint8_t maximized;
    EngineStringView icon_path;
} EngineWindowOptions;

uint32_t engine_abi_version(void);
/* Returns the message of the last failed call on this thread; free with engine_bytes_free. */
EngineBytes engine_last_error_message(void);
void engine_bytes_free(EngineBytes bytes);

/* A process can create one engine. */
EngineStatus engine_new(const EngineHostCallbacks *callbacks, Engine **output);
EngineStatus engine_free(Engine *engine);

/* Opens a window that shows the page bound to root; root = 0 shows the page unbound. uri is the
 * address of the page, against which its references resolve. A successful call takes over one
 * reference to root; after a failure the caller keeps it. The window appears once engine_run
 * processes the request. */
EngineStatus engine_window_open(
    Engine *engine,
    EngineStringView html,
    EngineStringView uri,
    uint64_t root,
    const EngineWindowOptions *options,
    uint64_t *output);
EngineStatus engine_window_close(Engine *engine, uint64_t window);
/* Runs the event loop until every window is closed or engine_quit is called. It can run once. */
EngineStatus engine_run(Engine *engine);
/* Ends the event loop; the windows still open close without window_closed. */
EngineStatus engine_quit(Engine *engine);

/* Reports a changed property; an empty property means any property or the items of a
 * collection. */
EngineStatus engine_model_changed(Engine *engine, uint64_t object, EngineStringView property);
/* Asks the engine thread to call dispatch_posted. */
EngineStatus engine_wake(Engine *engine);

#ifdef __cplusplus
}
#endif

#endif
