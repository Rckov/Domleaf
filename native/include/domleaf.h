#ifndef DOMLEAF_H
#define DOMLEAF_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// @file domleaf.h
/// Shows HTML pages in windows and binds them to application objects.
///
/// The engine belongs to the thread that calls domleaf_new; domleaf_run and domleaf_free must come
/// from that thread. domleaf_quit stops acceptance immediately on the engine thread.
/// domleaf_model_changed and domleaf_wake may queue work from another thread while the engine lives.
///
/// Text is UTF-8 without a terminator. Objects are nonzero ids chosen by the application; the
/// engine counts its references to them with retain and release. All supplied pointers must be
/// valid for the indicated operation and lengths must describe readable or writable memory.
/// A view may have a null data pointer only when its length is zero.

/// Version supported by this native library.
#define DOMLEAF_ABI_VERSION 8u

/// Status returned by synchronous calls and operation submissions.
typedef uint32_t DomleafStatus;

/// The operation succeeded or the request was accepted.
#define DOMLEAF_STATUS_OK 0u

/// An argument is outside the operation's contract.
#define DOMLEAF_STATUS_INVALID_ARGUMENT 1u

/// The caller used a thread-affine operation from another thread.
#define DOMLEAF_STATUS_WRONG_THREAD 2u

/// The operation is unavailable in the current state.
#define DOMLEAF_STATUS_INVALID_STATE 3u

/// The resource has been released.
#define DOMLEAF_STATUS_DISPOSED 4u

/// The requested operation is unavailable.
#define DOMLEAF_STATUS_UNSUPPORTED 5u

/// The platform cannot honor a requested option.
#define DOMLEAF_STATUS_UNSUPPORTED_OPTION 6u

/// The provider denied access.
#define DOMLEAF_STATUS_ACCESS_DENIED 7u

/// The requested resource does not exist.
#define DOMLEAF_STATUS_NOT_FOUND 8u

/// The operation required a new item, but an item already exists.
#define DOMLEAF_STATUS_ALREADY_EXISTS 9u

/// A stream or storage operation failed.
#define DOMLEAF_STATUS_IO_FAILURE 10u

/// A platform call failed.
#define DOMLEAF_STATUS_PLATFORM_FAILURE 11u

/// The loaded native library implements an incompatible ABI.
#define DOMLEAF_STATUS_ABI_MISMATCH 12u

/// The engine encountered an internal error.
#define DOMLEAF_STATUS_INTERNAL_FAILURE 13u

/// The binding value is null.
#define DOMLEAF_VALUE_NULL 0u

/// The boolean field contains the value.
#define DOMLEAF_VALUE_BOOL 1u

/// The signed integer field contains the value.
#define DOMLEAF_VALUE_INT 2u

/// The floating-point field contains the value.
#define DOMLEAF_VALUE_FLOAT 3u

/// The text field contains borrowed UTF-8.
#define DOMLEAF_VALUE_TEXT 4u

/// The object field identifies a host model.
#define DOMLEAF_VALUE_OBJECT 5u

/// The native window supplies the frame.
#define DOMLEAF_CHROME_NATIVE 0u

/// No system frame; the page draws the title bar. Elements with data-window-drag move the
/// window and maximize or restore it on a double click, and
/// data-window-action="minimize|maximize|close" acts on it when clicked.
#define DOMLEAF_CHROME_CUSTOM 1u

/// Opaque engine handle. Release with @ref domleaf_free.
typedef struct Domleaf Domleaf;

/// Document borrowed during the supplying UI callback.
typedef struct DomleafDocument DomleafDocument;

/// Owned bytes. Use @ref domleaf_bytes_free to release the allocation.
typedef struct DomleafBytes {
    /// Owned buffer address.
    uint8_t *data;

    /// Length in bytes.
    size_t length;
} DomleafBytes;

/// Borrowed byte range. UTF-8 text has no required terminator.
typedef struct DomleafStringView {
    /// Start of the borrowed bytes. May be NULL for zero length.
    const uint8_t *data;

    /// Length in bytes.
    size_t length;
} DomleafStringView;

/// Only the field selected by kind is meaningful. Values passed into callbacks are borrowed
/// for that callback. Object values returned by successful callbacks transfer one reference
/// to the engine; it eventually calls release.
typedef struct DomleafValue {
    /// Tag identifying the active value field.
    uint32_t kind;

    /// Boolean payload. Zero means false.
    uint8_t boolean;

    /// Signed integer payload.
    int64_t integer;

    /// Floating-point payload.
    double number;

    /// Text content of this node.
    DomleafStringView text;

    /// Nonzero host model identifier.
    uint64_t object;
} DomleafValue;

/// One UTF-8 name and value passed to a component factory.
typedef struct DomleafAttribute {
    /// Label shown for this file type filter.
    DomleafStringView name;

    /// Value reported by the event.
    DomleafStringView value;
} DomleafAttribute;

/// Owned node identifiers. Release with @ref domleaf_nodes_free.
typedef struct DomleafNodes {
    /// First node identifier in the owned array.
    uint64_t *data;

    /// Number of entries in the array.
    size_t length;
} DomleafNodes;

/// Coordinates in CSS pixels.
typedef struct DomleafPoint {
    /// Horizontal and vertical coordinates in CSS pixels.
    double x, y;
} DomleafPoint;

/// Position and size in CSS pixels.
typedef struct DomleafRect {
    /// Origin, width and height in CSS pixels.
    double x, y, width, height;
} DomleafRect;

/// Snapshot of the dispatched event. Only default_prevented is written back by the host;
/// it takes effect only when cancelable is nonzero. Strings are borrowed for the callback.
/// Modifiers: Shift=1, Control=2, Alt=4, Meta=8, CapsLock=16, NumLock=32, AltGraph=64.
/// Pointer type: none=0, mouse=1, pen=2, touch=3. Delta mode: pixels=0, lines=1.
/// Coordinates and geometry use CSS pixels; fields unrelated to this event are zero/empty.
typedef struct DomleafEvent {
    /// type: DOM event name. key: Logical key value. code: Physical key code. text: Input text. value: Reported control value.
    DomleafStringView type, key, code, text, value;

    /// target: Original event target, if present. current_target: Node whose handler is running, if present. pointer_id: Identifier of the pointer that produced the event.
    uint64_t target, current_target, pointer_id;

    /// modifiers: Modifier and lock states at dispatch. location: Keyboard location, distinguishing left, right and keypad keys where available. pointer_type: Device category reported for a pointer event. buttons: Bit mask of pressed pointer buttons. delta_mode: Units used for wheel deltas.
    uint32_t modifiers, location, pointer_type, buttons, delta_mode;

    /// Button associated with this event.
    int32_t button;

    /// client_x: Coordinate in CSS pixels. client_y: Coordinate in CSS pixels. page_x: Coordinate in CSS pixels. page_y: Coordinate in CSS pixels. screen_x: Coordinate in CSS pixels. screen_y: Coordinate in CSS pixels. offset_x: Coordinate in CSS pixels. offset_y: Coordinate in CSS pixels.
    double client_x, client_y, page_x, page_y, screen_x, screen_y, offset_x, offset_y;

    /// delta_x: Horizontal wheel movement in the units given by DeltaMode. delta_y: Vertical wheel movement in the units given by DeltaMode. pressure: Normalized pointer pressure. tangential_pressure: Normalized tangential pointer pressure. tilt_x: Pen tilt about the horizontal axis in degrees. tilt_y: Pen tilt about the vertical axis in degrees. twist: Rotation about the pen axis in degrees. altitude: Pen altitude angle in radians. azimuth: Pen azimuth angle in radians.
    double delta_x, delta_y, pressure, tangential_pressure, tilt_x, tilt_y, twist, altitude, azimuth;

    /// cancelable: Whether a handler can suppress the default action. default_prevented: Whether the default action has been suppressed. repeat: Whether this key event is a repeat. is_composing: Whether the event occurred during text composition. is_primary: Whether this is the primary pointer for its device type.
    uint8_t cancelable, default_prevented, repeat, is_composing, is_primary;
} DomleafEvent;

/// The document contains invalid markup.
#define DOMLEAF_DIAGNOSTIC_INVALID_MARKUP 1u

/// A binding names a property that the model does not expose.
#define DOMLEAF_DIAGNOSTIC_MISSING_PROPERTY 2u

/// Reading a bound value failed.
#define DOMLEAF_DIAGNOSTIC_BINDING_READ_FAILED 3u

/// Writing a bound value failed.
#define DOMLEAF_DIAGNOSTIC_BINDING_WRITE_FAILED 4u

/// Converting a bound value failed.
#define DOMLEAF_DIAGNOSTIC_CONVERSION_FAILED 5u

/// The requested resource was absent.
#define DOMLEAF_DIAGNOSTIC_RESOURCE_MISSING 6u

/// The resource provider reported an error.
#define DOMLEAF_DIAGNOSTIC_RESOURCE_FAILED 7u

/// A command failed during evaluation or execution.
#define DOMLEAF_DIAGNOSTIC_COMMAND_FAILED 8u

/// The requested platform service is unavailable.
#define DOMLEAF_DIAGNOSTIC_PLATFORM_UNAVAILABLE 9u

/// The platform service reported a failure.
#define DOMLEAF_DIAGNOSTIC_PLATFORM_FAILED 10u

/// The operation is invalid in the current context.
#define DOMLEAF_DIAGNOSTIC_INVALID_OPERATION 11u

/// The caller used a thread-affine operation from another thread.
#define DOMLEAF_DIAGNOSTIC_WRONG_THREAD 12u

/// The engine encountered an internal error.
#define DOMLEAF_DIAGNOSTIC_INTERNAL_FAILURE 13u

/// An operation failed.
#define DOMLEAF_DIAGNOSTIC_ERROR 3u

/// String views are borrowed for the report callback. Zero IDs and empty optional views
/// represent absent context. has_native_error distinguishes zero from an absent OS code.
typedef struct DomleafDiagnostic {
    /// code: Category of the reported condition. severity: Diagnostic severity.
    uint32_t code, severity;

    /// message: Human-readable description. resource_uri: Resource address, when known. component_uri: Address of the component definition, when known. binding_expression: Binding expression associated with the diagnostic. property_path: Model property involved, when known.
    DomleafStringView message, resource_uri, component_uri, binding_expression, property_path;

    /// window_id: Associated window identifier, or zero when absent. operation_id: Associated operation identifier, or zero when absent.
    uint64_t window_id, operation_id;

    /// Platform error number when the presence flag is set.
    int64_t native_error_code;

    /// Nonzero if a native error number is available.
    uint8_t has_native_error;
} DomleafDiagnostic;

/// Raised after the native window opens.
#define DOMLEAF_WINDOW_OPENED 1u

/// A native window closed.
#define DOMLEAF_WINDOW_CLOSED 2u

/// Window creation failed.
#define DOMLEAF_WINDOW_FAILED 3u

/// Client size or presentation has changed.
#define DOMLEAF_WINDOW_SNAPSHOT 4u

/// A close attempt includes this window.
#define DOMLEAF_WINDOW_CLOSE_PENDING 5u

/// The host must vote on the supplied close ticket.
#define DOMLEAF_WINDOW_CLOSING 6u

/// A veto ended the close attempt.
#define DOMLEAF_WINDOW_CLOSE_VETOED 7u

/// Functions through which the engine reaches the application; every function pointer is required.
/// Callbacks and user_data must remain valid until domleaf_free returns. Callbacks run on the
/// engine thread during domleaf_run; release also runs during domleaf_free for queued roots.
/// Callbacks do not nest. Queueing operations may be called from them; domleaf_dom_* operations
/// may also use the document supplied to execute/update_dom during that callback only.
/// They must not unwind or throw across the ABI. Functions returning uint8_t return 1
/// on success and 0 on failure, after which the engine calls error_message. Text and bytes a
/// callback returns stay valid until the next callback.
typedef struct DomleafHostCallbacks {
    /// Caller-owned context passed to each callback.
    void *user_data;

    /// Reads the named model property.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    /// @param name UTF-8 property name.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*get_property)(void *user_data, uint64_t object, DomleafStringView name, DomleafValue *result);

    /// Assigns a value to the named model property.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    /// @param name UTF-8 property name.
    /// @param value Borrowed input value.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*set_property)(void *user_data, uint64_t object, DomleafStringView name, const DomleafValue *value);

    /// Writes whether the command accepts this argument.
    /// @param user_data Caller context from the host callback table.
    /// @param command Host identifier of the command.
    /// @param parameter Borrowed command argument.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*can_execute)(void *user_data, uint64_t command, const DomleafValue *parameter, uint8_t *result);

    /// Invokes the command. Event and document are null for an invocation without a DOM event.
    /// @param user_data Caller context from the host callback table.
    /// @param command Host identifier of the command.
    /// @param parameter Borrowed command argument.
    /// @param event Event borrowed for this call, or NULL outside event dispatch.
    /// @param document Document borrowed for this event callback, or NULL outside event dispatch.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*execute)(void *user_data, uint64_t command, const DomleafValue *parameter, DomleafEvent *event, DomleafDocument *document);

    /// Converts a binding value using the named converter.
    /// @param user_data Caller context from the host callback table.
    /// @param converter UTF-8 converter name.
    /// @param value Borrowed input value.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*convert)(void *user_data, DomleafStringView converter, const DomleafValue *value, DomleafValue *result);

    /// Tests whether the object can be enumerated.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    /// @param result Receives the collection length, or -1 for a noncollection model.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*list_length)(void *user_data, uint64_t object, int64_t *result);

    /// Writes the item at a zero-based index.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    /// @param index Zero-based collection index.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*list_item)(void *user_data, uint64_t object, uint64_t index, DomleafValue *result);

    /// Formats a model object as UTF-8.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*display)(void *user_data, uint64_t object, DomleafStringView *result);

    /// Compares two model objects using host equality.
    /// @param user_data Caller context from the host callback table.
    /// @param left First object identifier.
    /// @param right Second object identifier.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*equals)(void *user_data, uint64_t left, uint64_t right, uint8_t *result);

    /// Writes the component model, or a null value for an unregistered tag.
    /// @param user_data Caller context from the host callback table.
    /// @param tag UTF-8 component tag.
    /// @param attributes Attribute views borrowed for the call.
    /// @param attributes_length Number of attributes.
    /// @param result Writable destination for the callback result.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*create_component)(void *user_data, DomleafStringView tag, const DomleafAttribute *attributes, size_t attributes_length, DomleafValue *result);

    /// Acquires one reference to the host object.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    void (*retain)(void *user_data, uint64_t object);

    /// Releases one acquired reference.
    /// @param user_data Caller context from the host callback table.
    /// @param object Nonzero model identifier supplied by the host.
    void (*release)(void *user_data, uint64_t object);

    /// Supplies the UTF-8 explanation for a failed host callback.
    /// @param user_data Caller context from the host callback table.
    /// @param message Writable view of the last host error message.
    void (*error_message)(void *user_data, DomleafStringView *message);

    /// Supplies resource bytes and a separate presence flag. Empty resources can be present.
    /// @param user_data Caller context from the host callback table.
    /// @param uri UTF-8 resource address.
    /// @param bytes Writable view of the resource bytes. Keep them readable until the next host callback.
    /// @param found Writable presence flag, including for a present resource with zero bytes.
    /// @return 1 on success, or 0 if the host has an error to report.
    uint8_t (*load_resource)(void *user_data, DomleafStringView uri, DomleafStringView *bytes, uint8_t *found);

    /// Receives a diagnostic borrowed for this callback.
    /// @param user_data Caller context from the host callback table.
    /// @param diagnostic Diagnostic snapshot borrowed for this callback.
    void (*report)(void *user_data, const DomleafDiagnostic *diagnostic);

    /// Handles a wake request on the engine thread.
    /// @param user_data Caller context from the host callback table.
    void (*dispatch_posted)(void *user_data);

    /// The UTF-8 detail is borrowed for this call only.
    /// Reports a lifecycle transition, state update or close decision on the engine thread.
    /// @param user_data Caller context from the host callback table.
    /// @param window Application window identifier.
    /// @param kind Window notification code.
    /// @param detail UTF-8 detail borrowed for this callback.
    /// @param width Client width in CSS pixels.
    /// @param height Client height in CSS pixels.
    /// @param state Native window presentation.
    /// @param ticket Close decision identifier for a closing notification.
    void (*window_event)(void *user_data, uint64_t window, uint32_t kind, DomleafStringView detail,
                         double width, double height, uint32_t state, uint64_t ticket);
} DomleafHostCallbacks;

/// Sizes are CSS pixels. icon_path names an .ico file or is empty.
typedef struct DomleafWindowOptions {
    /// Window or dialog caption in UTF-8.
    DomleafStringView title;

    /// Width in CSS pixels.
    double width;

    /// Height in CSS pixels.
    double height;

    /// Minimum client width in CSS pixels.
    double min_width;

    /// Minimum client height in CSS pixels.
    double min_height;

    /// System or custom window frame.
    uint32_t chrome;

    /// Nonzero if the user may resize the window.
    uint8_t resizable;

    /// Initial presentation: 0 normal, 1 minimized, 2 maximized.
    uint8_t initial_state; /* 0 normal, 1 minimized, 2 maximized
     * Owning window identifier, or zero for an independent window. */
    uint64_t owner; /* 0 for an independent window
     * Local icon path, or an empty view for the default icon. */
    DomleafStringView icon_path;
} DomleafWindowOptions;

/// Sets 960 x 640 CSS pixels, native chrome, normal state and resizing enabled.
/// Supply a nonempty resource URI to domleaf_window_open.
/// @return Initial settings for a 960 by 640 CSS pixel window.
static inline DomleafWindowOptions domleaf_window_options_init(void) {
    DomleafWindowOptions options = {0};
    options.width = 960;
    options.height = 640;
    options.resizable = 1;
    return options;
}

/// Reports the ABI implemented by this library.
/// @return The library ABI version.
uint32_t domleaf_abi_version(void);

/// The operation produced a successful result.
#define DOMLEAF_OPERATION_SUCCEEDED 1u

/// The operation completed with a cancellation reason.
#define DOMLEAF_OPERATION_CANCELED 2u

/// The operation completed with an SDK error.
#define DOMLEAF_OPERATION_FAILED 3u

/// The caller requested cancellation.
#define DOMLEAF_CANCEL_REQUESTED 1u

/// The owning window closed.
#define DOMLEAF_CANCEL_OWNER_CLOSED 2u

/// The application began shutting down.
#define DOMLEAF_CANCEL_APPLICATION_STOPPING 3u

/// Terminal status and optional payload, borrowed until complete returns.
typedef struct DomleafOperationResult {
    /// outcome: Terminal state: succeeded, canceled or failed. reason: Cause of cancellation for a canceled request. error: SDK status code for a failed operation.
    uint32_t outcome, reason, error;

    /// Human-readable description.
    DomleafStringView message;

    /// Borrowed payload selected by the operation and outcome.
    const void *value;

    /// Error code supplied by the platform.
    int64_t native_error;

    /// Nonzero if a native error number is available.
    uint8_t has_native_error;
} DomleafOperationResult;

/// Reads the platform error recorded for the last rejected call on this thread.
/// @param output Receives the platform code. Passing NULL returns zero.
/// @return Nonzero if a code was written.
uint8_t domleaf_last_native_error(int64_t *output);

/// Callbacks for an operation. Both are required on submission. Success transfers the context until release. Rejection leaves ownership with the caller.
typedef struct DomleafCompletion {
    /// Caller context delivered to completion and release.
    void *context;

    /// Receives the terminal result once for each accepted request.
    /// @param context Context transferred on acceptance.
    /// @param operation Accepted operation identifier.
    /// @param result Terminal result and optional payload, borrowed until this callback returns.
    void (*complete)(void *context, uint64_t operation, const DomleafOperationResult *result);

    /// Releases the context once after completion.
    /// @param context Context transferred on acceptance.
    void (*release)(void *context);
} DomleafCompletion;

/// Bit index in the availability mask of @ref DomleafCapabilities.
typedef uint32_t DomleafCapability;

/// Choose files. The multiple option controls the number of selections.
#define DOMLEAF_OPEN_FILE 0u

/// Choose multiple files.
#define DOMLEAF_OPEN_FILES 1u

/// Choose a single folder.
#define DOMLEAF_OPEN_FOLDER 2u

/// Choose multiple folders.
#define DOMLEAF_OPEN_FOLDERS 3u

/// Choose a file destination.
#define DOMLEAF_SAVE_FILE 4u

/// Show a window-owned message.
#define DOMLEAF_MESSAGE_DIALOG 5u

/// Open a selected file for reading.
#define DOMLEAF_READ_STORAGE 6u

/// Open a selected file for writing.
#define DOMLEAF_WRITE_STORAGE 7u

/// Launch a URI in its registered handler.
#define DOMLEAF_OPEN_URI 8u

/// Open a selected item with its registered handler.
#define DOMLEAF_OPEN_ITEM 9u

/// Show an item in its file manager.
#define DOMLEAF_REVEAL_ITEM 10u

/// Read or replace plain text on the clipboard.
#define DOMLEAF_CLIPBOARD_TEXT 11u

/// Read the platform color scheme.
#define DOMLEAF_THEME 12u

/// Read the platform preference for reduced motion.
#define DOMLEAF_REDUCED_MOTION 13u

/// Availability when the platform was queried.
typedef struct DomleafCapabilities {
    /// Availability mask with one bit per capability.
    uint64_t available;

    /// Nonzero if the save picker can omit its overwrite prompt.
    uint8_t can_disable_overwrite_confirmation;
} DomleafCapabilities;

/// Submit on the engine thread. Both callbacks are required. On rejection *operation is zero
/// and the caller owns context. Acceptance transfers context and yields a nonzero ID.
/// On a later engine turn, or during shutdown, complete runs once on the engine thread,
/// then release runs once. The result and its payload are borrowed until complete returns.
/// For a successful query value points to DomleafCapabilities. Bit N corresponds to capability N.
/// Requests a snapshot of the platform services available to the engine.
/// @param engine Live engine handle.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_get_capabilities(Domleaf *engine, DomleafCompletion callbacks, uint64_t *operation);

/// Any-thread submission. A successful completion is invoked on the engine thread, never
/// inline on the submit stack. Another thread can complete and release context before return.
/// @param engine Live engine handle.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_dispatch(Domleaf *engine, DomleafCompletion callbacks, uint64_t *operation);

/// Any thread may request cancellation while the engine lives. A late cancellation is harmless.
/// @param engine Live engine handle.
/// @param operation Nonzero identifier of the accepted operation.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_operation_cancel(Domleaf *engine, uint64_t operation);

/// Copies the diagnostic text for the last failed call on this thread.
/// @return Owned UTF-8 bytes. Release them with @ref domleaf_bytes_free.
DomleafBytes domleaf_last_error_message(void);

/// Releases an owned byte buffer returned by the library.
/// @param bytes Owned buffer returned by the library.
void domleaf_bytes_free(DomleafBytes bytes);

/// A process can create one engine. The callback table is copied; its storage need only remain
/// valid for this call. On failure output is unchanged.
/// Creates the engine on the calling UI thread.
/// @param callbacks Required host callback table. The library copies the table. Keep callback targets and context alive until engine destruction.
/// @param output Receives the owned engine on success. Unchanged on failure.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_new(const DomleafHostCallbacks *callbacks, Domleaf **output);

/// Accepts null. Otherwise call only after domleaf_run and all other engine calls have returned,
/// never from a callback. No concurrent or subsequent call may use the freed engine.
/// Callback state must still be available while pending root references are released.
/// Releases the engine and outstanding host references.
/// @param engine Engine to destroy, or NULL. All concurrent calls must have returned.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_free(Domleaf *engine);

/// Opens a window that shows the page bound to root; root = 0 shows the page unbound. uri is the
/// resource address loaded on the UI thread during creation, against which references resolve. A successful call takes over one
/// reference to root; after a failure the caller keeps it. The window appears once domleaf_run
/// processes the request.
/// Queues creation of a window displaying the requested resource.
/// @param engine Live engine handle.
/// @param uri UTF-8 resource address.
/// @param root Model object identifier, or zero for an unbound page.
/// @param options Settings for this request.
/// @param output Receives the new window identifier when the request is accepted.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_window_open(
    Domleaf *engine,
    DomleafStringView uri,
    uint64_t root,
    const DomleafWindowOptions *options,
    uint64_t *output);

/// Changes the window caption.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param title Window caption as a UTF-8 view.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_window_set_title(Domleaf *engine, uint64_t window, DomleafStringView title);

/// Requests a new client size in CSS pixels.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param width Client width in CSS pixels.
/// @param height Client height in CSS pixels.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_window_resize(Domleaf *engine, uint64_t window, double width, double height);

/// Requests a restored, minimized or maximized window.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param state Window state: 0 restored, 1 minimized, 2 maximized.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_window_set_state(Domleaf *engine, uint64_t window, uint32_t state);

/// Waits for native window creation from any thread. Canceling the wait leaves creation pending.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_window_wait_open(Domleaf *engine, uint64_t window, DomleafCompletion callbacks, uint64_t *operation);

/// Reference-counted provider grant.
typedef struct DomleafStorageItem DomleafStorageItem;

/// Reference-counted sequential stream independent of the engine. Keep the library loaded while resources or operations remain live.
typedef struct DomleafStream DomleafStream;

/// Reference-counted cancellation handle for one stream request.
typedef struct DomleafStreamOperation DomleafStreamOperation;

/// Provider metadata borrowed while the caller retains the item.
typedef struct DomleafStorageItemInfo {
    /// name: Provider or model name. uri: Provider address of the selected item. local_path: Optional local filesystem path. An empty view means unavailable.
    DomleafStringView name, uri, local_path;

    /// 1 for a file or 2 for a folder.
    uint32_t kind;
} DomleafStorageItemInfo;

/// Display label and file types offered by the picker.
typedef struct DomleafFileFilter {
    /// Provider or model name.
    DomleafStringView name;

    /// Array of filename extensions without leading dots.
    const DomleafStringView *extensions;

    /// Number of extension views.
    size_t extension_count;

    /// Array of MIME type views.
    const DomleafStringView *mime_types;

    /// Number of MIME type views.
    size_t mime_count;
} DomleafFileFilter;

/// Options copied when the owner submits a picker request.
typedef struct DomleafPickerOptions {
    /// One of the DOMLEAF_PICK constants.
    uint32_t kind;

    /// multiple: Nonzero to permit multiple selections. overwrite: Nonzero to request overwrite confirmation.
    uint8_t multiple, overwrite;

    /// title: Window or dialog caption in UTF-8. filename: Initial filename offered by the save picker. extension: Preferred filename extension.
    DomleafStringView title, filename, extension;

    /// Preferred starting folder, or null.
    const DomleafStorageItem *folder;

    /// Borrowed array of file type filters.
    const DomleafFileFilter *filters;

    /// Number of filters in the array.
    size_t filter_count;
} DomleafPickerOptions;

/// Array borrowed for the picker completion. Retain any item needed afterward.
typedef struct DomleafStorageItems {
    /// Borrowed item handles.
    const DomleafStorageItem *const *data;

    /// Number of entries in the array.
    size_t length;
} DomleafStorageItems;

/// Choose a single file.
#define DOMLEAF_PICK_FILE 1u

/// Choose a single folder.
#define DOMLEAF_PICK_FOLDER 2u

/// Choose a file destination.
#define DOMLEAF_PICK_SAVE 3u

/// Builds picker settings with overwrite confirmation enabled.
/// @param kind One of the DOMLEAF_PICK constants.
/// @return Settings for the specified picker kind.
static inline DomleafPickerOptions domleaf_picker_options_init(uint32_t kind) {
    DomleafPickerOptions options = {0};
    options.kind = kind;
    options.overwrite = 1;
    return options;
}

/// UI thread. All options are copied. The suggested folder must belong to this engine.
/// Success borrows a DomleafStorageItems until complete returns; retain each escaping item.
/// A dismissed picker succeeds with zero items. Choosing a save location does not open it.
/// Queues a file or folder picker for the owner window.
/// @param engine Live engine handle.
/// @param owner Identifier of the open window that owns this request.
/// @param options Settings for this request.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_pick(Domleaf *engine, uint64_t owner, const DomleafPickerOptions *options, DomleafCompletion callbacks, uint64_t *operation);

/// Acquires an additional reference to a storage item.
/// @param item Storage item with a live reference.
void domleaf_storage_item_retain(const DomleafStorageItem *item);

/// Releases one reference to a storage item.
/// @param item Storage item with a live reference.
void domleaf_storage_item_release(const DomleafStorageItem *item);

/// Reads provider metadata. An empty local path means the provider did not supply one.
/// @param item Storage item with a live reference.
/// @param output Receives provider metadata with string views borrowed from the item.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_storage_item_info(const DomleafStorageItem *item, DomleafStorageItemInfo *output);

/// Submits an absolute HTTP, HTTPS or mailto URI on the engine thread. The URI is copied before return.
/// Success means the handler accepted the request. Cancellation cannot recall a launch.
/// @param engine Live engine handle.
/// @param uri UTF-8 resource address.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_desktop_open_uri(Domleaf *engine, DomleafStringView uri, DomleafCompletion callbacks, uint64_t *operation);

/// Asks the platform to open the selected item on the engine thread. The caller can release its item after submission.
/// Success means the handler accepted the request. Cancellation cannot recall a launch.
/// @param engine Live engine handle.
/// @param item Storage item with a live reference.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_desktop_open_item(Domleaf *engine, const DomleafStorageItem *item, DomleafCompletion callbacks, uint64_t *operation);

/// Asks the file manager to reveal an item on the engine thread. The caller can release its item after submission.
/// Success supplies a borrowed uint32_t: 1 if selection was requested, 2 if the container was opened.
/// @param engine Live engine handle.
/// @param item Storage item with a live reference.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_desktop_reveal(Domleaf *engine, const DomleafStorageItem *item, DomleafCompletion callbacks, uint64_t *operation);

/// Platform theme and motion preferences.
typedef struct DomleafPreferences {
    /// Theme: 0 unknown, 1 light, 2 dark. Motion: 0 unknown, 1 full, 2 reduced.
    uint32_t theme, motion;
} DomleafPreferences;

/// Reads the current theme and motion preferences.
/// @param engine Live engine handle.
/// @param output Receives a snapshot of theme and motion preferences.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_preferences_current(Domleaf *engine, DomleafPreferences *output);

/// Installs or replaces the preference listener on the UI thread.
/// @param engine Live engine handle.
/// @param context User pointer passed to the listener. Keep it valid until replacement, removal or shutdown.
/// @param changed UI-thread listener, or NULL to unsubscribe.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_preferences_listen(Domleaf *engine, void *context, void (*changed)(void *, DomleafPreferences));

/// Opens a sequential stream on the engine thread. Completion borrows the stream on success.
/// Cancellation does not undo file creation or truncation.
/// @param engine Live engine handle.
/// @param item Storage item with a live reference.
/// @param mode 0 for read, 1 for create-new, 2 for replace or 3 for append.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_storage_open(Domleaf *engine, const DomleafStorageItem *item, uint32_t mode, DomleafCompletion callbacks, uint64_t *operation);

/// Acquires an additional reference to an engine-independent stream.
/// @param stream Stream with a live reference.
void domleaf_stream_retain(const DomleafStream *stream);

/// Releases one stream reference.
/// @param stream Stream with a live reference.
void domleaf_stream_release(const DomleafStream *stream);

/// Reads up to the requested byte count.
#define DOMLEAF_STREAM_READ 1u

/// Writes all supplied bytes or reports a failure.
#define DOMLEAF_STREAM_WRITE 2u

/// Flushes pending stream writes.
#define DOMLEAF_STREAM_FLUSH 3u

/// Performs a sequential read, write or flush on the calling thread.
/// @param stream Stream with a live reference.
/// @param kind Operation or picker kind.
/// @param data Readable write buffer or writable read buffer, valid until return. Pass NULL for flush.
/// @param length Buffer size in bytes.
/// @param count Writable byte count for reads. A successful write or flush sets it to zero. A zero-byte read into a nonempty buffer indicates EOF.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_stream_io(const DomleafStream *stream, uint32_t kind, uint8_t *data, size_t length, size_t *count);

/// Queues stream I/O. Writes copy input before acceptance. The I/O executor delivers the result.
/// Bytes from a successful read are borrowed for the completion callback.
/// @param stream Stream with a live reference.
/// @param kind Operation or picker kind.
/// @param data Write bytes copied on submission. Pass NULL for read or flush.
/// @param length Byte count to write or maximum number of bytes to read. Use zero for flush.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable caller-owned operation handle. Release it with @ref domleaf_stream_operation_release.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_stream_submit(const DomleafStream *stream, uint32_t kind, const uint8_t *data, size_t length,
                                   DomleafCompletion callbacks, const DomleafStreamOperation **operation);

/// Requests cancellation of a stream operation. Completed operations are unaffected.
/// @param operation Stream operation handle.
void domleaf_stream_operation_cancel(const DomleafStreamOperation *operation);

/// Reads the identifier of a submitted stream operation.
/// @param operation Stream operation handle.
/// @return The operation identifier, or zero for NULL.
uint64_t domleaf_stream_operation_id(const DomleafStreamOperation *operation);

/// Releases the caller's stream operation handle.
/// @param operation Stream operation handle.
void domleaf_stream_operation_release(const DomleafStreamOperation *operation);

/// Closes the stream and optionally notifies the caller when pending work has finished.
/// @param stream Stream with a live reference.
/// @param notification Optional completion notification, or NULL.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_stream_close(const DomleafStream *stream, const DomleafCompletion *notification);

/// The OK button.
#define DOMLEAF_BUTTONS_OK 1u

/// Offers OK and Cancel.
#define DOMLEAF_BUTTONS_OK_CANCEL 2u

/// Offers Yes and No.
#define DOMLEAF_BUTTONS_YES_NO 3u

/// Offers Yes, No and Cancel.
#define DOMLEAF_BUTTONS_YES_NO_CANCEL 4u

/// The OK button.
#define DOMLEAF_MESSAGE_OK 1u

/// The dialog returned Cancel.
#define DOMLEAF_MESSAGE_CANCEL 2u

/// The user chose Yes.
#define DOMLEAF_MESSAGE_YES 3u

/// The user chose No.
#define DOMLEAF_MESSAGE_NO 4u

/// Caption, body and permitted choices for a message dialog.
typedef struct DomleafMessageOptions {
    /// title: Window or dialog caption in UTF-8. text: Message shown to the user.
    DomleafStringView title, text;

    /// buttons: Button combination offered by the dialog. default_button: Initially selected message button, or zero for the default.
    uint32_t buttons, default_button;
} DomleafMessageOptions;

/// Builds settings for a message with an OK button.
/// @return Initial settings for an OK dialog.
static inline DomleafMessageOptions domleaf_message_options_init(void) {
    DomleafMessageOptions options = {0};
    options.buttons = DOMLEAF_BUTTONS_OK;
    return options;
}

/// Queues a modal for the open owner on its UI thread. Inputs are copied before acceptance.
/// Success borrows a uint32_t choice during completion. Owner close and shutdown cancel.
/// @param engine Live engine handle.
/// @param owner Identifier of the open window that owns this request.
/// @param options Settings for this request.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_show_message(Domleaf *engine, uint64_t owner, const DomleafMessageOptions *options,
                                 DomleafCompletion callbacks, uint64_t *operation);

/// Successful close and exit results borrow a boolean byte until complete returns.
/// The host must vote once for each CLOSING decision, using its exact ticket.
/// Requests a close decision for a window and its descendants.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_window_request_close(Domleaf *engine, uint64_t window, DomleafCompletion callbacks, uint64_t *operation);

/// Requests an orderly application exit. A window can veto the attempt.
/// @param engine Live engine handle.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_request_exit(Domleaf *engine, DomleafCompletion callbacks, uint64_t *operation);

/// Submits the host's decision for a pending close ticket.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param ticket Ticket from the current closing notification.
/// @param allow Nonzero to accept closure, zero to veto.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_window_vote(Domleaf *engine, uint64_t window, uint64_t ticket, uint8_t allow);

/// Reads clipboard text on the open owner's UI thread. Success supplies NULL if no plain text exists,
/// or a borrowed @ref DomleafStringView if it does. The view may be empty.
/// @param engine Live engine handle.
/// @param owner Identifier of the open window that owns this request.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_clipboard_get_text(Domleaf *engine, uint64_t owner, DomleafCompletion callbacks, uint64_t *operation);

/// Replaces clipboard text on the open owner's UI thread. Input is copied before return.
/// Embedded NUL is invalid. Success has no payload.
/// @param engine Live engine handle.
/// @param owner Identifier of the open window that owns this request.
/// @param text UTF-8 text view.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_clipboard_set_text(Domleaf *engine, uint64_t owner, DomleafStringView text, DomleafCompletion callbacks, uint64_t *operation);

/// Runs once until every window is closed and queued requests are processed, or domleaf_quit
/// is called. After a pre-run quit the first run only completes cleanup. Later runs are rejected.
/// @param engine Live engine handle.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_run(Domleaf *engine);

/// Forces the event loop to stop on its owning thread. Pending close decisions do not delay shutdown. The C host must finish tracking any windows still open when @ref domleaf_run returns.
/// @param engine Live engine handle.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_quit(Domleaf *engine);

/// Reports a changed property; an empty property means any property or the items of a
/// collection.
/// @param engine Live engine handle.
/// @param object Host model identifier.
/// @param property UTF-8 property name, or an empty view to invalidate the whole object.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_model_changed(Domleaf *engine, uint64_t object, DomleafStringView property);

/// Requests a call to the host's dispatch callback on the engine thread.
/// @param engine Live engine handle.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_wake(Domleaf *engine);

/// Submit on the UI thread. On success the payload points to a DomleafDocument that
/// is usable only inside complete, on that same thread. Closing the owner cancels an
/// accepted request that has not executed. Context ownership follows DomleafCompletion.
/// Queues access to the window document on its UI thread.
/// @param engine Live engine handle.
/// @param window Identifier of the window in this engine.
/// @param callbacks Callbacks and context as specified by @ref DomleafCompletion.
/// @param operation Writable operation ID. Zero on rejection.
/// @return @ref DOMLEAF_STATUS_OK if accepted, otherwise the reason for rejection.
DomleafStatus domleaf_window_update_dom(Domleaf *engine, uint64_t window, DomleafCompletion callbacks, uint64_t *operation);

/// Document and node ids are borrowed for the supplying callback and belong to that document.
/// Use only on its engine thread. Never store the document pointer for a later callback.
/// Queries return a snapshot; free nodes with domleaf_nodes_free and bytes with domleaf_bytes_free.
/// Invalid selectors, deleted nodes and invalid tree operations return an error.
/// Imperative changes do not write the model or compile new bindings; a binding refresh may
/// overwrite its own values. Geometry is from the most recent layout.
/// root=0 queries the document; node=0 clears focus or selects viewport scrolling.
/// before=0 appends. Newly created detached nodes are discarded when the callback returns.
/// Releases an owned array of node identifiers.
/// @param nodes Array returned by a DOM query or child enumeration.
void domleaf_nodes_free(DomleafNodes nodes);

/// Finds nodes matching a CSS selector.
/// @param document Document borrowed for the current UI callback.
/// @param root Subtree root, or zero for the whole document.
/// @param selector UTF-8 CSS selector.
/// @param first_only Nonzero to stop after the first match.
/// @param output Receives an owned snapshot. Release it with @ref domleaf_nodes_free.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_query(DomleafDocument *document, uint64_t root, DomleafStringView selector, uint8_t first_only, DomleafNodes *output);

/// Looks up the node's parent.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param output Receives the parent identifier, or zero when the node has no parent.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_parent(DomleafDocument *document, uint64_t node, uint64_t *output);

/// Collects the node's direct children in document order.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param output Receives an owned snapshot. Release it with @ref domleaf_nodes_free.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_children(DomleafDocument *document, uint64_t node, DomleafNodes *output);

/// Reads the element tag name.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param output Receives owned UTF-8 bytes. Release them with @ref domleaf_bytes_free.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_tag(DomleafDocument *document, uint64_t node, DomleafBytes *output);

/// Reads the node's text content.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param output Receives owned UTF-8 bytes. Release them with @ref domleaf_bytes_free.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_get_text(DomleafDocument *document, uint64_t node, DomleafBytes *output);

/// Replaces the node's text content.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param text UTF-8 text view.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_set_text(DomleafDocument *document, uint64_t node, DomleafStringView text);

/// Looks up an element attribute, distinguishing an absent attribute from an empty value.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param name UTF-8 attribute name.
/// @param output Receives owned UTF-8 bytes. Release them with @ref domleaf_bytes_free.
/// @param found Writable presence flag. Nonzero means the attribute exists.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_get_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name, DomleafBytes *output, uint8_t *found);

/// Sets or replaces an element attribute.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param name UTF-8 attribute name.
/// @param value UTF-8 attribute value.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_set_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name, DomleafStringView value);

/// Removes an element attribute if present.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param name UTF-8 attribute name.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_remove_attribute(DomleafDocument *document, uint64_t node, DomleafStringView name);

/// Creates a detached element for insertion during the current callback.
/// @param document Document borrowed for the current UI callback.
/// @param name UTF-8 element tag name.
/// @param output Receives the new element identifier.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_create_element(DomleafDocument *document, DomleafStringView name, uint64_t *output);

/// Creates a detached text node for insertion during the current callback.
/// @param document Document borrowed for the current UI callback.
/// @param text UTF-8 text view.
/// @param output Receives the new text node identifier.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_create_text(DomleafDocument *document, DomleafStringView text, uint64_t *output);

/// Inserts a node before a child or appends it.
/// @param document Document borrowed for the current UI callback.
/// @param parent Destination parent identifier.
/// @param child Node to insert.
/// @param before Child to insert before, or zero to append.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_insert(DomleafDocument *document, uint64_t parent, uint64_t child, uint64_t before);

/// Removes the node and its subtree.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_remove(DomleafDocument *document, uint64_t node);

/// Moves or clears keyboard focus.
/// @param document Document borrowed for the current UI callback.
/// @param node Element identifier, or zero to clear focus.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_focus(DomleafDocument *document, uint64_t node);

/// Reads the node's bounds from the most recent layout.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @param output Receives bounds in CSS pixels from the most recent layout.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_rect(DomleafDocument *document, uint64_t node, DomleafRect *output);

/// Reads the current scroll offset.
/// @param document Document borrowed for the current UI callback.
/// @param node Element identifier, or zero for the viewport.
/// @param output Receives horizontal and vertical scroll offsets in CSS pixels.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_scroll_position(DomleafDocument *document, uint64_t node, DomleafPoint *output);

/// Sets a scroll offset in CSS pixels.
/// @param document Document borrowed for the current UI callback.
/// @param node Element identifier, or zero for the viewport.
/// @param x Horizontal scroll offset in CSS pixels.
/// @param y Vertical scroll offset in CSS pixels.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_scroll_to(DomleafDocument *document, uint64_t node, double x, double y);

/// Scrolls the containing view to show the node.
/// @param document Document borrowed for the current UI callback.
/// @param node Identifier in this document.
/// @return @ref DOMLEAF_STATUS_OK on success, or a DOMLEAF_STATUS error code.
DomleafStatus domleaf_dom_scroll_into_view(DomleafDocument *document, uint64_t node);

#ifdef __cplusplus
}
#endif

#endif
