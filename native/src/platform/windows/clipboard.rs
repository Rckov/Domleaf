use crate::CallError;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

type Output = Option<Result<String, std::string::FromUtf16Error>>;

pub(crate) fn transfer(
    window: &dyn Window,
    text: Option<&str>,
) -> Result<Option<String>, CallError> {
    unsafe extern "C" {
        fn domleaf_win_clipboard(
            owner: isize,
            text: *const u16,
            length: usize,
            receive: extern "C" fn(*mut std::ffi::c_void, *const u16, usize),
            output: *mut std::ffi::c_void,
        ) -> u32;
    }
    extern "C" fn receive(output: *mut std::ffi::c_void, data: *const u16, len: usize) {
        unsafe {
            *output.cast::<Output>() =
                Some(String::from_utf16(std::slice::from_raw_parts(data, len)));
        }
    }
    let handle = window
        .window_handle()
        .map_err(|e| CallError::failure(e.to_string()))?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err(CallError::failure(
            "Missing Windows clipboard owner.".into(),
        ));
    };
    let wide = text.map(|s| s.encode_utf16().chain([0]).collect::<Vec<_>>());
    let (data, len) = wide
        .as_ref()
        .map_or((std::ptr::null(), 0), |w| (w.as_ptr(), w.len() - 1));
    let mut output: Output = None;
    let code = unsafe {
        domleaf_win_clipboard(
            handle.hwnd.get(),
            data,
            len,
            receive,
            std::ptr::from_mut(&mut output).cast(),
        )
    };
    if code != 0 {
        return Err(CallError {
            status: crate::DOMLEAF_STATUS_PLATFORM_FAILURE,
            native_code: Some(i64::from(code)),
            message: format!(
                "Windows clipboard: {}",
                std::io::Error::from_raw_os_error(code as i32)
            ),
        });
    }
    output
        .transpose()
        .map_err(|e| CallError::failure(e.to_string()))
}

pub(crate) fn available() -> bool {
    unsafe extern "C" {
        fn domleaf_win_clipboard_available() -> bool;
    }
    unsafe { domleaf_win_clipboard_available() }
}
