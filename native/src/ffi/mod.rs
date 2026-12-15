use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice::from_raw_parts;

/// Version supported by this native library.
pub const DOMLEAF_ABI_VERSION: u32 = 8;

/// The operation succeeded or the request was accepted.
pub const DOMLEAF_STATUS_OK: u32 = 0;

/// An argument is outside the operation's contract.
pub const DOMLEAF_STATUS_INVALID_ARGUMENT: u32 = 1;

/// The caller used a thread-affine operation from another thread.
pub const DOMLEAF_STATUS_WRONG_THREAD: u32 = 2;

/// The operation is unavailable in the current state.
pub const DOMLEAF_STATUS_INVALID_STATE: u32 = 3;

/// The resource has been released.
pub const DOMLEAF_STATUS_DISPOSED: u32 = 4;

/// The requested operation is unavailable.
pub const DOMLEAF_STATUS_UNSUPPORTED: u32 = 5;

/// The platform cannot honor a requested option.
pub const DOMLEAF_STATUS_UNSUPPORTED_OPTION: u32 = 6;

/// The provider denied access.
pub const DOMLEAF_STATUS_ACCESS_DENIED: u32 = 7;

/// The requested resource does not exist.
pub const DOMLEAF_STATUS_NOT_FOUND: u32 = 8;

/// The operation required a new item, but an item already exists.
pub const DOMLEAF_STATUS_ALREADY_EXISTS: u32 = 9;

/// A stream or storage operation failed.
pub const DOMLEAF_STATUS_IO_FAILURE: u32 = 10;

/// A platform call failed.
pub const DOMLEAF_STATUS_PLATFORM_FAILURE: u32 = 11;

/// The loaded native library implements an incompatible ABI.
pub const DOMLEAF_STATUS_ABI_MISMATCH: u32 = 12;

/// The engine encountered an internal error.
pub const DOMLEAF_STATUS_INTERNAL_FAILURE: u32 = 13;

/// The native window supplies the frame.
pub const DOMLEAF_CHROME_NATIVE: u32 = 0;

/// The document supplies the title bar and frame controls.
pub const DOMLEAF_CHROME_CUSTOM: u32 = 1;

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST_NATIVE_CODE: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy)]
#[repr(C)]
/// UTF-8 bytes owned by the caller. Release the allocation once with `domleaf_bytes_free`.
pub struct EngineBytes {
    /// Start of the buffer, or null for an empty view.
    pub data: *mut u8,

    /// Length in bytes.
    pub length: usize,
}

pub(crate) fn owned_bytes(value: String) -> EngineBytes {
    let bytes = value.into_bytes().into_boxed_slice();
    EngineBytes {
        length: bytes.len(),
        data: Box::into_raw(bytes).cast(),
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
/// Borrowed UTF-8 data. Length is measured in bytes; a null pointer requires zero length.
pub struct EngineStringView {
    /// Start of the buffer, or null for an empty view.
    pub data: *const u8,

    /// Length in bytes.
    pub length: usize,
}

pub(crate) fn string_view(text: &str) -> EngineStringView {
    EngineStringView {
        data: text.as_ptr(),
        length: text.len(),
    }
}

/// Initial window settings. Sizes are client dimensions in CSS pixels.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineWindowOptions {
    /// Window or dialog caption in UTF-8.
    pub title: EngineStringView,

    /// Width in CSS pixels.
    pub width: f64,

    /// Height in CSS pixels.
    pub height: f64,

    /// Minimum client width in CSS pixels.
    pub min_width: f64,

    /// Minimum client height in CSS pixels.
    pub min_height: f64,

    /// System or custom window frame.
    pub chrome: u32,

    /// Nonzero if the user may resize the window.
    pub resizable: u8,

    /// Initial presentation: 0 normal, 1 minimized, 2 maximized.
    pub initial_state: u8,

    /// Owning window identifier, or zero for an independent window.
    pub owner: u64,

    /// Local icon path, or an empty view for the default icon.
    pub icon_path: EngineStringView,
}

pub(crate) struct CallError {
    pub(crate) native_code: Option<i64>,
    pub(crate) status: u32,
    pub(crate) message: String,
}

impl CallError {
    pub(crate) fn invalid(message: &str) -> Self {
        Self {
            native_code: None,
            status: DOMLEAF_STATUS_INVALID_ARGUMENT,
            message: message.to_owned(),
        }
    }

    pub(crate) fn failure(message: String) -> Self {
        Self {
            native_code: None,
            status: DOMLEAF_STATUS_PLATFORM_FAILURE,
            message,
        }
    }
}

pub(crate) fn call(operation: impl FnOnce() -> Result<(), CallError>) -> u32 {
    let (status, message, native_code) = match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(())) => return DOMLEAF_STATUS_OK,
        Ok(Err(error)) => (error.status, error.message, error.native_code),
        Err(payload) => {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| {
                    payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_owned())
                })
                .unwrap_or_else(|| "panic in the engine".to_owned());
            (DOMLEAF_STATUS_INTERNAL_FAILURE, message, None)
        }
    };
    LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(message));
    LAST_NATIVE_CODE.set(native_code);
    status
}

pub(crate) unsafe fn read_slice<'input>(
    data: *const u8,
    length: usize,
) -> Result<&'input [u8], CallError> {
    if length == 0 {
        return Ok(&[]);
    }
    if data.is_null() {
        return Err(CallError::invalid("a null pointer has a nonzero length"));
    }
    if length > isize::MAX as usize {
        return Err(CallError::invalid(
            "byte length exceeds the addressable range",
        ));
    }
    Ok(unsafe { from_raw_parts(data, length) })
}

pub(crate) unsafe fn read_text(view: EngineStringView) -> Result<String, CallError> {
    let bytes = unsafe { read_slice(view.data, view.length) }?;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| CallError::invalid("text is not valid UTF-8"))
}

/// Reports the ABI implemented by this library.
#[unsafe(no_mangle)]
pub extern "C" fn domleaf_abi_version() -> u32 {
    DOMLEAF_ABI_VERSION
}

/// Copies the diagnostic text for the last failed call on this thread.
#[unsafe(no_mangle)]
pub extern "C" fn domleaf_last_error_message() -> EngineBytes {
    let message = LAST_ERROR
        .with(|slot| slot.borrow().clone())
        .unwrap_or_default();
    owned_bytes(message)
}

/// Reads the platform error recorded for the last rejected call on this thread.
///
/// # Safety
/// A non-null output must be writable. Returns one when the last failure on this thread provided a native code.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_last_native_error(output: *mut i64) -> u8 {
    if let Some(code) = LAST_NATIVE_CODE.get()
        && !output.is_null()
    {
        unsafe {
            output.write(code);
        }
        return 1;
    }
    0
}

/// Releases an owned byte buffer returned by the library.
///
/// # Safety
///
/// `bytes` must be an owned byte buffer returned by this library and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_bytes_free(bytes: EngineBytes) {
    if !bytes.data.is_null() {
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(bytes.data, bytes.length)) });
    }
}
