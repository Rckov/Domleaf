use crate::runtime::operation::{Completion, Work};
use crate::storage::Item;
use crate::{CallError, Engine, EngineStringView, call, owned, read_text};

unsafe fn submit(
    engine: *mut Engine,
    callbacks: Completion,
    output: *mut u64,
    make: impl FnOnce(&Engine) -> Result<Work, CallError>,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing desktop operation output."));
        }
        unsafe {
            output.write(0);
        }
        let engine = unsafe { owned(engine) }?;
        engine.shared.ensure_active()?;
        let id = engine.shared.submit_operation(callbacks, make(engine)?)?;
        unsafe {
            output.write(id);
        }
        Ok(())
    })
}

/// Requests launch of an absolute HTTP, HTTPS or mailto URI.
///
/// # Safety
/// The engine and input must be valid during submission on its thread. Accepted callbacks live until release.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_desktop_open_uri(
    engine: *mut Engine,
    uri: EngineStringView,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    unsafe {
        submit(engine, callbacks, output, |_| {
            let uri = read_text(uri)?;
            if uri.chars().any(char::is_control) {
                return Err(CallError::invalid("Control character in URI."));
            }
            let parsed = url::Url::parse(&uri)
                .map_err(|_| CallError::invalid("An absolute URI is required."))?;
            if !matches!(parsed.scheme(), "http" | "https" | "mailto") {
                return Err(CallError {
                    native_code: None,
                    status: crate::DOMLEAF_STATUS_UNSUPPORTED,
                    message: "Unsupported URI scheme.".into(),
                });
            }
            Ok(Work::Desktop {
                kind: 1,
                target: parsed.into(),
            })
        })
    }
}

unsafe fn item_operation(
    engine: *mut Engine,
    item: *const Item,
    callbacks: Completion,
    output: *mut u64,
    kind: u32,
) -> u32 {
    unsafe {
        submit(engine, callbacks, output, |engine| {
            let item = item
                .as_ref()
                .ok_or_else(|| CallError::invalid("Missing storage item."))?;
            item.verify(&engine.shared)?;
            let target = item
                .grant
                .to_str()
                .ok_or_else(|| CallError::invalid("Invalid storage grant."))?
                .to_owned();
            Ok(Work::Desktop { kind, target })
        })
    }
}
/// Asks the platform to open the selected file or folder.
///
/// # Safety
/// Submit a live SDK storage item on its application thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_desktop_open_item(
    engine: *mut Engine,
    item: *const Item,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    unsafe { item_operation(engine, item, callbacks, output, 2) }
}

/// Asks the file manager to select an item or open its containing folder.
///
/// # Safety
/// The result borrows a RevealResult integer during the callback. The item belongs to this engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_desktop_reveal(
    engine: *mut Engine,
    item: *const Item,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    unsafe { item_operation(engine, item, callbacks, output, 3) }
}
