use winit::icon::Icon;
use winit::platform::windows::{WinIcon, WindowAttributesWindows};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

pub(crate) fn load_icon(path: &str) -> Result<Icon, String> {
    WinIcon::from_path(path, None)
        .map(Icon::from)
        .map_err(|error| format!("icon '{path}' failed to load: {error}"))
}

pub(crate) fn window_attributes(
    attributes: WindowAttributes,
    custom_chrome: bool,
    icon: Option<Icon>,
    owner: Option<&dyn Window>,
) -> Result<WindowAttributes, String> {
    let mut windows = WindowAttributesWindows::default()
        .with_undecorated_shadow(custom_chrome)
        .with_taskbar_icon(icon);
    if let Some(owner) = owner {
        let handle = owner.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Invalid Windows owner handle.".into());
        };
        windows = windows.with_owner_window(handle.hwnd.get() as *mut _);
    }
    Ok(attributes.with_platform_attributes(Box::new(windows)))
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnableWindow(hwnd: *mut std::ffi::c_void, enabled: i32) -> i32;
}

pub(crate) struct ModalOwner {
    _window: std::sync::Arc<dyn Window>,
    hwnd: std::num::NonZeroIsize,
    restore: bool,
}

impl ModalOwner {
    pub(crate) fn disable(window: std::sync::Arc<dyn Window>) -> Result<Self, String> {
        let handle = window.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Invalid Windows window handle.".into());
        };
        let hwnd = handle.hwnd;
        let previously_disabled = unsafe { EnableWindow(hwnd.get() as *mut _, 0) } != 0;
        Ok(Self {
            _window: window,
            hwnd,
            restore: !previously_disabled,
        })
    }
}

impl Drop for ModalOwner {
    fn drop(&mut self) {
        if self.restore {
            unsafe {
                EnableWindow(self.hwnd.get() as *mut _, 1);
            }
        }
    }
}
pub(crate) mod picker;
pub(crate) mod preferences;

pub(crate) fn desktop(kind: u32, target: &str) -> Result<u32, crate::CallError> {
    unsafe extern "C" {
        fn domleaf_win_desktop(
            kind: u32,
            target: *const u16,
            parent: *const u16,
            result: *mut u32,
        ) -> i32;
    }
    let parent = std::path::Path::new(target)
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or_default();
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut result = 0;
    let hr = unsafe {
        domleaf_win_desktop(
            kind,
            wide(target).as_ptr(),
            wide(parent).as_ptr(),
            &mut result,
        )
    };
    if hr >= 0 {
        return Ok(result);
    }
    let status = match hr as u32 {
        0x80070002 | 0x80070003 => crate::DOMLEAF_STATUS_NOT_FOUND,
        0x80070005 => crate::DOMLEAF_STATUS_ACCESS_DENIED,
        0x80070483 => crate::DOMLEAF_STATUS_UNSUPPORTED,
        _ => crate::DOMLEAF_STATUS_PLATFORM_FAILURE,
    };
    Err(crate::CallError {
        native_code: Some(i64::from(hr)),
        status,
        message: format!("Windows Shell failed (HRESULT {hr:#010x})."),
    })
}

pub(crate) fn cancel_io(worker: &std::thread::JoinHandle<()>) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CancelSynchronousIo(thread: *mut std::ffi::c_void) -> i32;
    }
    if unsafe { CancelSynchronousIo(worker.as_raw_handle()) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
pub(crate) mod clipboard;
