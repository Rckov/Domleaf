use std::ffi::c_void;
use std::ptr;

use crate::{
    CallError, DOMLEAF_STATUS_PLATFORM_FAILURE, DOMLEAF_STATUS_OK, Engine, EngineStringView, Request, call,
    read_text, shared, string_view,
};

type Complete = unsafe extern "C" fn(*mut c_void, u64, u64, u32, EngineStringView);

pub(crate) struct ClipboardRequest {
    pub(crate) window: u64,
    request: u64,
    complete: Complete,
}

impl ClipboardRequest {
    pub(crate) fn finish(self, host: *mut c_void, result: Result<Option<String>, String>) {
        let (status, text) = match &result {
            Ok(text) => (DOMLEAF_STATUS_OK, text.as_deref()),
            Err(problem) => (DOMLEAF_STATUS_PLATFORM_FAILURE, Some(problem.as_str())),
        };
        let value = text.map_or(
            EngineStringView {
                data: ptr::null(),
                length: 0,
            },
            string_view,
        );
        unsafe { (self.complete)(host, self.window, self.request, status, value) };
    }
}

/// # Safety
/// The engine and result callback must remain valid as specified in domleaf.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_clipboard_get_text(
    engine: *mut Engine,
    window: u64,
    request: u64,
    complete: Option<Complete>,
) -> u32 {
    call(|| {
        let complete = complete.ok_or_else(|| CallError::invalid("missing clipboard callback"))?;
        unsafe { shared(engine) }?.send(Request::Clipboard(
            ClipboardRequest {
                window,
                request,
                complete,
            },
            None,
        ));
        Ok(())
    })
}

/// # Safety
/// As for domleaf_clipboard_get_text; text must also be readable during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_clipboard_set_text(
    engine: *mut Engine,
    window: u64,
    request: u64,
    text: EngineStringView,
    complete: Option<Complete>,
) -> u32 {
    call(|| {
        let complete = complete.ok_or_else(|| CallError::invalid("missing clipboard callback"))?;
        let text = unsafe { read_text(text) }?;
        if text.contains('\0') {
            return Err(CallError::invalid(
                "clipboard text contains a null character",
            ));
        }
        unsafe { shared(engine) }?.send(Request::Clipboard(
            ClipboardRequest {
                window,
                request,
                complete,
            },
            Some(text),
        ));
        Ok(())
    })
}
