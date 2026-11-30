use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice::from_raw_parts;

pub const DOMLEAF_ABI_VERSION: u32 = 8;

pub const DOMLEAF_STATUS_OK: u32 = 0;
pub const DOMLEAF_STATUS_INVALID_ARGUMENT: u32 = 1;
pub const DOMLEAF_STATUS_WRONG_THREAD: u32 = 2;
pub const DOMLEAF_STATUS_INVALID_STATE: u32 = 3;
pub const DOMLEAF_STATUS_DISPOSED: u32 = 4;
pub const DOMLEAF_STATUS_UNSUPPORTED: u32 = 5;
pub const DOMLEAF_STATUS_UNSUPPORTED_OPTION: u32 = 6;
pub const DOMLEAF_STATUS_ACCESS_DENIED: u32 = 7;
pub const DOMLEAF_STATUS_NOT_FOUND: u32 = 8;
pub const DOMLEAF_STATUS_ALREADY_EXISTS: u32 = 9;
pub const DOMLEAF_STATUS_IO_FAILURE: u32 = 10;
pub const DOMLEAF_STATUS_PLATFORM_FAILURE: u32 = 11;
pub const DOMLEAF_STATUS_ABI_MISMATCH: u32 = 12;
pub const DOMLEAF_STATUS_INTERNAL_FAILURE: u32 = 13;

pub const DOMLEAF_CHROME_NATIVE: u32 = 0;
pub const DOMLEAF_CHROME_CUSTOM: u32 = 1;

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST_NATIVE_CODE: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy)]
#[repr(C)]
/// UTF-8 bytes owned by the caller. Release the allocation once with `domleaf_bytes_free`.
pub struct EngineBytes {
    pub data: *mut u8,
    pub length: usize,
}

pub(crate) fn owned_bytes(value: String) -> EngineBytes {
    let bytes = value.into_bytes().into_boxed_slice();
    EngineBytes { length: bytes.len(), data: Box::into_raw(bytes).cast() }
}

#[derive(Clone, Copy)]
#[repr(C)]
/// Borrowed UTF-8 data. Length is measured in bytes; a null pointer requires zero length.
pub struct EngineStringView {
    pub data: *const u8,
    pub length: usize,
}

pub(crate) fn string_view(text: &str) -> EngineStringView {
    EngineStringView { data: text.as_ptr(), length: text.len() }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineWindowOptions {
    pub title: EngineStringView,
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
    pub chrome: u32,
    pub resizable: u8,
    pub initial_state: u8,
    pub owner: u64,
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
        return Err(CallError::invalid("byte length exceeds the addressable range"));
    }
    Ok(unsafe { from_raw_parts(data, length) })
}

pub(crate) unsafe fn read_text(view: EngineStringView) -> Result<String, CallError> {
    let bytes = unsafe { read_slice(view.data, view.length) }?;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| CallError::invalid("text is not valid UTF-8"))
}

#[unsafe(no_mangle)]
pub extern "C" fn domleaf_abi_version() -> u32 {
    DOMLEAF_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn domleaf_last_error_message() -> EngineBytes {
    let message = LAST_ERROR
        .with(|slot| slot.borrow().clone())
        .unwrap_or_default();
    owned_bytes(message)
}
/// # Safety
/// A non-null output must be writable. Returns one when the last failure on this thread provided a native code.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_last_native_error(output: *mut i64) -> u8 {
    if let Some(code) = LAST_NATIVE_CODE.get() && !output.is_null() {
        unsafe { output.write(code); }
        return 1;
    }
    0
}

/// # Safety
///
/// `bytes` must be an owned byte buffer returned by this library and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_bytes_free(bytes: EngineBytes) {
    if !bytes.data.is_null() {
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(bytes.data, bytes.length)) });
    }
}
