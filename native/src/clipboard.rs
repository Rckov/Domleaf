use crate::runtime::operation::{Completion, Work};
use crate::{CallError, Engine, EngineStringView, call, owned, read_text};

unsafe fn clipboard(
    engine: *mut Engine,
    owner: u64,
    text: Option<EngineStringView>,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let engine = unsafe { owned(engine) }?;
        engine.shared.ensure_active()?;
        let text = text.map(|view| unsafe { read_text(view) }).transpose()?;
        if text.as_ref().is_some_and(|value| value.contains('\0')) {
            return Err(CallError::invalid(
                "Clipboard text contains a null character.",
            ));
        }
        let id = engine
            .shared
            .submit_operation(callbacks, Work::Clipboard { owner, text })?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Reads plain text for an open window. A successful result distinguishes an absent format from empty text.
///
/// # Safety
/// Submit from the engine thread with a live owner and writable output. On acceptance the
/// engine owns the callback context. The UTF-8 result is borrowed during completion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_clipboard_get_text(
    engine: *mut Engine,
    owner: u64,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    unsafe { clipboard(engine, owner, None, callbacks, output) }
}

/// Replaces the clipboard with the supplied plain text.
///
/// # Safety
/// The read operation's ownership rules apply. Text must be readable during this call only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_clipboard_set_text(
    engine: *mut Engine,
    owner: u64,
    text: EngineStringView,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    unsafe { clipboard(engine, owner, Some(text), callbacks, output) }
}
