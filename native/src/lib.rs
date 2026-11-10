use std::cell::{Cell, RefCell, UnsafeCell};
use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{self, slice_from_raw_parts_mut};
use std::rc::Rc;
use std::slice::from_raw_parts;
use std::sync::Arc;
use std::thread::{self, ThreadId};
use std::time::Instant;

use engine_core::{Core, CoreError, CoreOptions, HandleError, PowerPreference};

mod diagnostics;
mod document;
mod host;
mod input;
mod model;
mod rendering;
mod resources;

pub use diagnostics::*;
pub use document::*;
pub use host::*;
pub use input::*;
pub use model::*;
pub use rendering::*;
pub use resources::*;

pub const ENGINE_ABI_VERSION: u32 = 3;

pub const ENGINE_STATUS_OK: u32 = 0;
pub const ENGINE_STATUS_INVALID_ARGUMENT: u32 = 1;
pub const ENGINE_STATUS_WRONG_THREAD: u32 = 2;
pub const ENGINE_STATUS_INVALID_HANDLE: u32 = 3;
pub const ENGINE_STATUS_STALE_HANDLE: u32 = 4;
pub const ENGINE_STATUS_FOREIGN_HANDLE: u32 = 5;
pub const ENGINE_STATUS_CROSS_DOCUMENT_HANDLE: u32 = 6;
pub const ENGINE_STATUS_DESTROYED_HANDLE: u32 = 7;
pub const ENGINE_STATUS_INVALID_MUTATION: u32 = 8;
pub const ENGINE_STATUS_UNSUPPORTED_RESOURCE_SCHEME: u32 = 9;
pub const ENGINE_STATUS_RESOURCE_LIMIT: u32 = 10;
pub const ENGINE_STATUS_UNRESOLVED_DOCUMENT: u32 = 11;
pub const ENGINE_STATUS_DOCUMENT_FAILURE: u32 = 12;
pub const ENGINE_STATUS_ADAPTER_UNAVAILABLE: u32 = 13;
pub const ENGINE_STATUS_DEVICE_CREATION: u32 = 14;
pub const ENGINE_STATUS_GPU_EXECUTION: u32 = 15;
pub const ENGINE_STATUS_GPU_READBACK: u32 = 16;
pub const ENGINE_STATUS_DEVICE_LOST: u32 = 17;
pub const ENGINE_STATUS_UNSUPPORTED_OPERATION: u32 = 18;
pub const ENGINE_STATUS_PANIC: u32 = 19;
pub const ENGINE_STATUS_NO_FRAME: u32 = 20;
pub const ENGINE_STATUS_REENTRANT: u32 = 21;

pub const ENGINE_POWER_LOW: u32 = 0;
pub const ENGINE_POWER_HIGH: u32 = 1;

pub const ENGINE_COLOR_LIGHT: u32 = 0;
pub const ENGINE_COLOR_DARK: u32 = 1;

pub const ENGINE_RESOURCE_AUTHOR_STYLESHEET: u32 = 0;
pub const ENGINE_RESOURCE_RASTER_IMAGE: u32 = 1;
pub const ENGINE_RESOURCE_SVG_DOCUMENT: u32 = 2;
pub const ENGINE_RESOURCE_FONT: u32 = 3;

pub const ENGINE_INPUT_POINTER_MOVE: u32 = 0;
pub const ENGINE_INPUT_POINTER_DOWN: u32 = 1;
pub const ENGINE_INPUT_POINTER_UP: u32 = 2;
pub const ENGINE_INPUT_POINTER_CANCEL: u32 = 3;
pub const ENGINE_INPUT_POINTER_LEAVE: u32 = 4;
pub const ENGINE_INPUT_WHEEL: u32 = 5;
pub const ENGINE_INPUT_KEY_DOWN: u32 = 6;
pub const ENGINE_INPUT_KEY_UP: u32 = 7;
pub const ENGINE_INPUT_TEXT: u32 = 8;
pub const ENGINE_INPUT_IME_PREEDIT: u32 = 9;
pub const ENGINE_INPUT_IME_COMMIT: u32 = 10;
pub const ENGINE_INPUT_IME_CANCEL: u32 = 11;
pub const ENGINE_INPUT_FOCUS_GAINED: u32 = 12;
pub const ENGINE_INPUT_FOCUS_LOST: u32 = 13;

pub const ENGINE_POINTER_MOUSE: u32 = 0;
pub const ENGINE_POINTER_TOUCH: u32 = 1;
pub const ENGINE_POINTER_PEN: u32 = 2;

pub const ENGINE_POINTER_BUTTON_PRIMARY: u32 = 0;
pub const ENGINE_POINTER_BUTTON_SECONDARY: u32 = 1;
pub const ENGINE_POINTER_BUTTON_AUXILIARY: u32 = 2;
pub const ENGINE_POINTER_BUTTON_BACK: u32 = 3;
pub const ENGINE_POINTER_BUTTON_FORWARD: u32 = 4;

pub const ENGINE_POINTER_BUTTONS_PRIMARY: u32 = 1 << 0;
pub const ENGINE_POINTER_BUTTONS_SECONDARY: u32 = 1 << 1;
pub const ENGINE_POINTER_BUTTONS_AUXILIARY: u32 = 1 << 2;
pub const ENGINE_POINTER_BUTTONS_BACK: u32 = 1 << 3;
pub const ENGINE_POINTER_BUTTONS_FORWARD: u32 = 1 << 4;

pub const ENGINE_MODIFIER_SHIFT: u32 = 1 << 0;
pub const ENGINE_MODIFIER_CONTROL: u32 = 1 << 1;
pub const ENGINE_MODIFIER_ALT: u32 = 1 << 2;
pub const ENGINE_MODIFIER_META: u32 = 1 << 3;

pub const ENGINE_KEY_UNIDENTIFIED: u32 = 0;
pub const ENGINE_KEY_NAMED: u32 = 1;
pub const ENGINE_KEY_CHARACTER: u32 = 2;

pub const ENGINE_NAMED_KEY_ALT: u32 = 0;
pub const ENGINE_NAMED_KEY_ARROW_DOWN: u32 = 1;
pub const ENGINE_NAMED_KEY_ARROW_LEFT: u32 = 2;
pub const ENGINE_NAMED_KEY_ARROW_RIGHT: u32 = 3;
pub const ENGINE_NAMED_KEY_ARROW_UP: u32 = 4;
pub const ENGINE_NAMED_KEY_BACKSPACE: u32 = 5;
pub const ENGINE_NAMED_KEY_CONTROL: u32 = 6;
pub const ENGINE_NAMED_KEY_DELETE: u32 = 7;
pub const ENGINE_NAMED_KEY_END: u32 = 8;
pub const ENGINE_NAMED_KEY_ENTER: u32 = 9;
pub const ENGINE_NAMED_KEY_ESCAPE: u32 = 10;
pub const ENGINE_NAMED_KEY_HOME: u32 = 11;
pub const ENGINE_NAMED_KEY_INSERT: u32 = 12;
pub const ENGINE_NAMED_KEY_META: u32 = 13;
pub const ENGINE_NAMED_KEY_PAGE_DOWN: u32 = 14;
pub const ENGINE_NAMED_KEY_PAGE_UP: u32 = 15;
pub const ENGINE_NAMED_KEY_SHIFT: u32 = 16;
pub const ENGINE_NAMED_KEY_SPACE: u32 = 17;
pub const ENGINE_NAMED_KEY_TAB: u32 = 18;

pub const ENGINE_KEY_LOCATION_STANDARD: u32 = 0;
pub const ENGINE_KEY_LOCATION_LEFT: u32 = 1;
pub const ENGINE_KEY_LOCATION_RIGHT: u32 = 2;
pub const ENGINE_KEY_LOCATION_NUMPAD: u32 = 3;

pub const ENGINE_UI_EVENT_CLICK: u32 = 0;
pub const ENGINE_UI_EVENT_INPUT: u32 = 1;
pub const ENGINE_UI_EVENT_FOCUS: u32 = 2;
pub const ENGINE_UI_EVENT_BLUR: u32 = 3;

pub const ENGINE_UI_DATA_NONE: u32 = 0;
pub const ENGINE_UI_DATA_TEXT: u32 = 1;

pub const ENGINE_DIAGNOSTIC_INFORMATION: u32 = 0;
pub const ENGINE_DIAGNOSTIC_WARNING: u32 = 1;

pub const ENGINE_DIAGNOSTIC_RENDERER_INITIALIZED: u32 = 0;
pub const ENGINE_DIAGNOSTIC_MISSING_RESOURCE: u32 = 1;
pub const ENGINE_DIAGNOSTIC_CAPABILITY_UNAVAILABLE: u32 = 2;
pub const ENGINE_DIAGNOSTIC_DEVICE_LOST: u32 = 3;
pub const ENGINE_DIAGNOSTIC_BINDING_ERROR: u32 = 4;

pub const ENGINE_NODE_DOCUMENT: u32 = 0;
pub const ENGINE_NODE_ELEMENT: u32 = 1;
pub const ENGINE_NODE_ANONYMOUS_BLOCK: u32 = 2;
pub const ENGINE_NODE_TEXT: u32 = 3;
pub const ENGINE_NODE_COMMENT: u32 = 4;

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineBytes {
    pub data: *mut u8,
    pub length: usize,
}

/// Engine options; `size` is the byte size of the structure the caller compiled against.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineOptions {
    pub size: u32,
    pub power_preference: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineStringView {
    pub data: *const u8,
    pub length: usize,
}

#[repr(C)]
pub struct EngineDocumentSource {
    pub html: EngineStringView,
    pub author_css: *const EngineStringView,
    pub author_css_length: usize,
    pub base_resource_uri: EngineStringView,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineViewport {
    pub width: f64,
    pub height: f64,
    pub scale_factor: f64,
    pub color_scheme: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EnginePoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
pub struct EngineHandleArray {
    pub data: *mut u64,
    pub length: usize,
}

#[repr(C)]
pub struct EngineNodeAttribute {
    pub name: EngineBytes,
    pub value: EngineBytes,
}

#[repr(C)]
pub struct EngineNodeSnapshot {
    pub kind: u32,
    pub name: EngineBytes,
    pub text: EngineBytes,
    pub attributes: *mut EngineNodeAttribute,
    pub attributes_length: usize,
    pub children: EngineHandleArray,
}

#[repr(C)]
pub struct EngineResourceSource {
    pub uri: EngineStringView,
    pub kind: u32,
    pub data: *const u8,
    pub length: usize,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineRenderResult {
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
pub struct EngineReadback {
    pub width: u32,
    pub height: u32,
    pub pixels: EngineBytes,
}

#[repr(C)]
pub struct EngineInputEvent {
    pub kind: u32,
    pub pointer_id: u64,
    pub pointer_kind: u32,
    pub is_primary: u8,
    pub position: EnginePoint,
    pub button: u32,
    pub buttons: u32,
    pub modifiers: u32,
    pub delta_x: f64,
    pub delta_y: f64,
    pub key_kind: u32,
    pub named_key: u32,
    pub key_text: EngineStringView,
    pub physical_key: EngineStringView,
    pub key_location: u32,
    pub repeat: u8,
    pub text: EngineStringView,
    pub has_ime_selection: u8,
    pub ime_selection_start: usize,
    pub ime_selection_end: usize,
}

#[repr(C)]
pub struct EngineUiEvent {
    pub target: u64,
    pub kind: u32,
    pub data_kind: u32,
    pub text: EngineBytes,
}

#[repr(C)]
pub struct EngineUiEventArray {
    pub data: *mut EngineUiEvent,
    pub length: usize,
}

#[repr(C)]
pub struct EngineDiagnosticContext {
    pub key: EngineBytes,
    pub value: EngineBytes,
}

#[repr(C)]
pub struct EngineDiagnostic {
    pub code: u32,
    pub severity: u32,
    pub document: u64,
    pub node: u64,
    pub message: EngineBytes,
    pub context: *mut EngineDiagnosticContext,
    pub context_length: usize,
}

#[repr(C)]
pub struct EngineDiagnosticArray {
    pub data: *mut EngineDiagnostic,
    pub length: usize,
}

/// The object behind `Engine *`.
///
/// Calls share `&Engine`; the mutable state sits in an `UnsafeCell` and is reached only through
/// [`EngineAccess`], which the `busy` flag makes exclusive. A call made while another call is
/// running, for example from a model callback or from a window message during a modal loop, is
/// rejected with `ENGINE_STATUS_REENTRANT`. Other threads touch only `thread` and `signals`.
pub struct Engine {
    thread: ThreadId,
    poisoned: Cell<bool>,
    busy: Cell<bool>,
    /// A window wanted to paint while a call was running.
    deferred_paint: Cell<bool>,
    pub(crate) signals: Arc<model::Signals>,
    state: UnsafeCell<EngineState>,
}

/// Everything an exported call may change.
pub(crate) struct EngineState {
    pub(crate) core: Core,
    pub(crate) model: Option<Rc<model::NativeModelHost>>,
    pub(crate) host: host::Host,
    /// The origin of animation time.
    pub(crate) started: Instant,
}

/// Exclusive access to the engine state for the duration of one call.
pub(crate) struct EngineAccess<'engine> {
    engine: &'engine Engine,
    state: &'engine mut EngineState,
}

impl EngineAccess<'_> {
    pub(crate) fn engine(&self) -> &Engine {
        self.engine
    }
}

impl Deref for EngineAccess<'_> {
    type Target = EngineState;

    fn deref(&self) -> &EngineState {
        self.state
    }
}

impl DerefMut for EngineAccess<'_> {
    fn deref_mut(&mut self) -> &mut EngineState {
        self.state
    }
}

impl Drop for EngineAccess<'_> {
    fn drop(&mut self) {
        if self.engine.deferred_paint.take() {
            self.state.host.invalidate_all();
        }
        self.engine.busy.set(false);
        // Signals that arrived while the engine was busy were not applied; wake again.
        if self.engine.signals.has_pending() {
            host::wake(&self.engine.signals);
        }
    }
}

impl Engine {
    /// Enters the engine on its owning thread.
    pub(crate) fn enter(&self) -> Result<EngineAccess<'_>, NativeCallError> {
        if self.thread != thread::current().id() {
            return Err(NativeCallError::wrong_thread());
        }
        if self.poisoned.get() {
            return Err(NativeCallError::poisoned());
        }
        if self.busy.replace(true) {
            return Err(NativeCallError {
                status: ENGINE_STATUS_REENTRANT,
                message: "engine called again while a call or callback is running".to_owned(),
            });
        }
        // SAFETY: `busy` was false and is now true, so no other access to the state exists until
        // the returned guard resets it.
        let state = unsafe { &mut *self.state.get() };
        Ok(EngineAccess {
            engine: self,
            state,
        })
    }

    /// Repaints every window once the running call ends.
    pub(crate) fn defer_paint(&self) {
        self.deferred_paint.set(true);
    }

    /// Makes the engine unusable after a panic.
    pub(crate) fn poison(&self) {
        self.poisoned.set(true);
    }
}

pub(crate) struct NativeCallError {
    pub(crate) status: u32,
    pub(crate) message: String,
}

impl NativeCallError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self {
            status: ENGINE_STATUS_INVALID_ARGUMENT,
            message: message.into(),
        }
    }

    pub(crate) fn invalid_handle(kind: &str) -> Self {
        Self {
            status: ENGINE_STATUS_INVALID_HANDLE,
            message: format!("{kind} handle is zero"),
        }
    }

    fn wrong_thread() -> Self {
        Self {
            status: ENGINE_STATUS_WRONG_THREAD,
            message: "engine called from a thread that did not create it".to_owned(),
        }
    }

    fn poisoned() -> Self {
        Self {
            status: ENGINE_STATUS_PANIC,
            message: "engine is unavailable after a panic".to_owned(),
        }
    }

    pub(crate) fn no_frame() -> Self {
        Self {
            status: ENGINE_STATUS_NO_FRAME,
            message: "the window has no frame to present".to_owned(),
        }
    }
}

impl From<CoreError> for NativeCallError {
    fn from(error: CoreError) -> Self {
        let status = match &error {
            CoreError::InvalidArgument { .. } => ENGINE_STATUS_INVALID_ARGUMENT,
            CoreError::WrongThread => ENGINE_STATUS_WRONG_THREAD,
            CoreError::Handle(HandleError::Invalid) => ENGINE_STATUS_INVALID_HANDLE,
            CoreError::Handle(HandleError::Stale) => ENGINE_STATUS_STALE_HANDLE,
            CoreError::Handle(HandleError::Foreign) => ENGINE_STATUS_FOREIGN_HANDLE,
            CoreError::Handle(HandleError::CrossDocument) => ENGINE_STATUS_CROSS_DOCUMENT_HANDLE,
            CoreError::Handle(HandleError::Destroyed) => ENGINE_STATUS_DESTROYED_HANDLE,
            CoreError::InvalidMutation { .. } => ENGINE_STATUS_INVALID_MUTATION,
            CoreError::UnsupportedResourceScheme { .. } => {
                ENGINE_STATUS_UNSUPPORTED_RESOURCE_SCHEME
            }
            CoreError::ResourceLimit { .. } => ENGINE_STATUS_RESOURCE_LIMIT,
            CoreError::UnresolvedDocument => ENGINE_STATUS_UNRESOLVED_DOCUMENT,
            CoreError::DocumentFailure { .. } => ENGINE_STATUS_DOCUMENT_FAILURE,
            CoreError::AdapterUnavailable => ENGINE_STATUS_ADAPTER_UNAVAILABLE,
            CoreError::DeviceCreation { .. } => ENGINE_STATUS_DEVICE_CREATION,
            CoreError::GpuExecution { .. } => ENGINE_STATUS_GPU_EXECUTION,
            CoreError::GpuReadback { .. } => ENGINE_STATUS_GPU_READBACK,
            CoreError::DeviceLost => ENGINE_STATUS_DEVICE_LOST,
            CoreError::UnsupportedOperation { .. } => ENGINE_STATUS_UNSUPPORTED_OPERATION,
        };
        Self {
            status,
            message: error.to_string(),
        }
    }
}

/// Runs one exported call, records its error message and turns a panic into a status.
pub(crate) fn run_ffi_call(
    engine: *mut Engine,
    operation: impl FnOnce() -> Result<(), NativeCallError>,
) -> u32 {
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(())) => {
            LAST_ERROR.with(|slot| *slot.borrow_mut() = None);
            ENGINE_STATUS_OK
        }
        Ok(Err(error)) => {
            LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(error.message));
            error.status
        }
        Err(payload) => {
            if !engine.is_null() && is_owner_thread(engine) {
                // SAFETY: the pointer is live by the exported function contract; `poisoned` is a
                // cell that only the owning thread uses.
                unsafe { (*engine).poisoned.set(true) };
            }
            // Dropping the payload could panic again inside its destructor.
            std::mem::forget(payload);
            LAST_ERROR.with(|slot| {
                *slot.borrow_mut() = Some("panic at the native ABI boundary".to_owned());
            });
            ENGINE_STATUS_PANIC
        }
    }
}

/// Reads the owning thread without creating a reference to the engine.
fn is_owner_thread(engine: *mut Engine) -> bool {
    // SAFETY: `thread` is never written after creation, so reading it races with nothing.
    let owner = unsafe { ptr::addr_of!((*engine).thread).read() };
    owner == thread::current().id()
}

/// Enters the engine for one call on its owning thread.
///
/// # Safety
///
/// `engine` must be null or a live pointer returned by `engine_new`.
pub(crate) unsafe fn borrow_engine<'engine>(
    engine: *mut Engine,
) -> Result<EngineAccess<'engine>, NativeCallError> {
    if engine.is_null() {
        return Err(NativeCallError::invalid("engine pointer is null"));
    }
    if !is_owner_thread(engine) {
        return Err(NativeCallError::wrong_thread());
    }
    // SAFETY: the pointer is live; every call shares the engine and `enter` makes state access
    // exclusive.
    unsafe { &*engine }.enter()
}

/// Converts a required handle argument; zero is rejected.
pub(crate) fn required<T>(handle: Option<T>, kind: &str) -> Result<T, NativeCallError> {
    handle.ok_or_else(|| NativeCallError::invalid_handle(kind))
}

fn convert_power_preference(value: u32) -> Result<PowerPreference, NativeCallError> {
    match value {
        ENGINE_POWER_LOW => Ok(PowerPreference::LowPower),
        ENGINE_POWER_HIGH => Ok(PowerPreference::HighPerformance),
        _ => Err(NativeCallError::invalid("unknown power preference")),
    }
}

/// Moves a vector into a boxed slice owned by the caller until the matching free function.
pub(crate) fn leak_slice<T>(values: Vec<T>) -> (*mut T, usize) {
    if values.is_empty() {
        return (ptr::null_mut(), 0);
    }
    let values = Box::leak(values.into_boxed_slice());
    (values.as_mut_ptr(), values.len())
}

/// Takes back a slice returned by [`leak_slice`].
///
/// # Safety
///
/// `data` and `length` must come from one `leak_slice` call and must not be freed twice.
pub(crate) unsafe fn reclaim_slice<T>(data: *mut T, length: usize) -> Option<Box<[T]>> {
    if data.is_null() {
        return None;
    }
    // SAFETY: by this function's contract the pair is one leaked boxed slice.
    Some(unsafe { Box::from_raw(slice_from_raw_parts_mut(data, length)) })
}

pub(crate) fn into_owned_bytes(bytes: Vec<u8>) -> EngineBytes {
    let (data, length) = leak_slice(bytes);
    EngineBytes { data, length }
}

/// # Safety
///
/// `bytes` must be empty or come from [`into_owned_bytes`] and must not be freed twice.
pub(crate) unsafe fn free_bytes(bytes: EngineBytes) {
    // SAFETY: forwarded from this function's contract.
    drop(unsafe { reclaim_slice(bytes.data, bytes.length) });
}

pub(crate) fn into_handle_array(handles: Vec<u64>) -> EngineHandleArray {
    let (data, length) = leak_slice(handles);
    EngineHandleArray { data, length }
}

/// Writes a result into caller storage that `require_output` already accepted.
///
/// # Safety
///
/// `output` must point to writable, aligned storage for one `T`.
pub(crate) unsafe fn write_output<T>(output: *mut T, value: T) {
    // SAFETY: forwarded from this function's contract.
    unsafe { output.write(value) };
}

pub(crate) fn require_output<T>(output: *mut T) -> Result<(), NativeCallError> {
    if output.is_null() {
        Err(NativeCallError::invalid("output pointer is null"))
    } else {
        Ok(())
    }
}

/// Copies a borrowed UTF-8 string.
///
/// # Safety
///
/// A non-null `view.data` must point to `view.length` readable bytes for this call.
pub(crate) unsafe fn read_utf8(view: EngineStringView) -> Result<String, NativeCallError> {
    // SAFETY: forwarded from this function's contract.
    let bytes = unsafe { read_slice(view.data, view.length, "string")? };
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| NativeCallError::invalid("string is not valid UTF-8"))
}

/// Copies a borrowed UTF-8 string where a null pointer with zero length means no string.
///
/// # Safety
///
/// As for [`read_utf8`].
pub(crate) unsafe fn read_optional_utf8(
    view: EngineStringView,
) -> Result<Option<String>, NativeCallError> {
    if view.data.is_null() {
        if view.length == 0 {
            return Ok(None);
        }
        return Err(NativeCallError::invalid("null string has nonzero length"));
    }
    // SAFETY: forwarded from this function's contract.
    unsafe { read_utf8(view) }.map(Some)
}

/// # Safety
///
/// A non-null `data` must point to `length` readable, aligned values for this call.
pub(crate) unsafe fn read_slice<'input, T>(
    data: *const T,
    length: usize,
    name: &'static str,
) -> Result<&'input [T], NativeCallError> {
    if length == 0 {
        return Ok(&[]);
    }
    if data.is_null() {
        return Err(NativeCallError::invalid(format!(
            "{name} pointer is null with a nonzero length"
        )));
    }
    // SAFETY: forwarded from this function's contract.
    Ok(unsafe { from_raw_parts(data, length) })
}

/// Reads a caller structure that begins with a `uint32_t size` field.
///
/// Fields beyond `size` keep the values of `default`, so callers compiled against an older,
/// shorter structure keep working.
///
/// # Safety
///
/// `input` must be null or point to at least `size` readable bytes that start with the size.
pub(crate) unsafe fn read_sized<T: Copy>(
    input: *const T,
    default: T,
    name: &'static str,
) -> Result<T, NativeCallError> {
    if input.is_null() {
        return Err(NativeCallError::invalid(format!("{name} pointer is null")));
    }
    // SAFETY: the structure starts with its size by this function's contract.
    let size = unsafe { input.cast::<u32>().read_unaligned() } as usize;
    if size < size_of::<u32>() {
        return Err(NativeCallError::invalid(format!(
            "{name} size is too small"
        )));
    }
    let mut value = default;
    let copied = size.min(size_of::<T>());
    // SAFETY: the caller provides `size` readable bytes and `value` has `size_of::<T>()`.
    unsafe {
        ptr::copy_nonoverlapping(
            input.cast::<u8>(),
            ptr::addr_of_mut!(value).cast::<u8>(),
            copied,
        );
    }
    Ok(value)
}

#[unsafe(no_mangle)]
pub extern "C" fn engine_abi_version() -> u32 {
    ENGINE_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn engine_last_error_message() -> EngineBytes {
    let message = LAST_ERROR.with(|slot| slot.borrow().clone().unwrap_or_default());
    into_owned_bytes(message.into_bytes())
}

/// # Safety
///
/// `bytes` must be empty or have been returned by the native library and not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_bytes_free(bytes: EngineBytes) {
    // SAFETY: forwarded from this function's contract.
    unsafe { free_bytes(bytes) };
}

/// # Safety
///
/// `handles` must be empty or have been returned by the native library and not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_handles_free(handles: EngineHandleArray) {
    // SAFETY: forwarded from this function's contract.
    drop(unsafe { reclaim_slice(handles.data, handles.length) });
}

/// # Safety
///
/// `options` must point to an `EngineOptions` of at least `options->size` bytes. `output` must
/// point to writable storage for one `Engine` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_new(
    options: *const EngineOptions,
    output: *mut *mut Engine,
) -> u32 {
    run_ffi_call(ptr::null_mut(), || {
        require_output(output)?;
        let defaults = EngineOptions {
            size: size_of::<EngineOptions>() as u32,
            power_preference: ENGINE_POWER_HIGH,
        };
        // SAFETY: required by this function's contract.
        let options = unsafe { read_sized(options, defaults, "options")? };
        let core = Core::new(CoreOptions {
            power_preference: convert_power_preference(options.power_preference)?,
        })?;
        let engine = Box::new(Engine {
            thread: thread::current().id(),
            poisoned: Cell::new(false),
            busy: Cell::new(false),
            deferred_paint: Cell::new(false),
            signals: Arc::default(),
            state: UnsafeCell::new(EngineState {
                core,
                model: None,
                host: host::Host::default(),
                started: Instant::now(),
            }),
        });
        // SAFETY: `output` was checked and is writable by this function's contract.
        unsafe { write_output(output, Box::into_raw(engine)) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be null or a live pointer returned by `engine_new`. A live pointer must be
/// freed once, on the thread that created it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_free(engine: *mut Engine) -> u32 {
    run_ffi_call(ptr::null_mut(), || {
        if engine.is_null() {
            return Ok(());
        }
        if !is_owner_thread(engine) {
            return Err(NativeCallError::wrong_thread());
        }
        {
            // SAFETY: the pointer is live by the function contract.
            let mut access = unsafe { &*engine }.enter()?;
            // Windows refer to the engine, so they go first.
            host::destroy_all(&mut access);
        }
        // SAFETY: engine_new allocated this pointer, no call is running, and the owner frees it
        // once.
        drop(unsafe { Box::from_raw(engine) });
        Ok(())
    })
}
