use crate::picker::Options;
use crate::{CallError, Shared};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[repr(C)]
struct Filter {
    name: *const u16,
    pattern: *const u16,
}
#[repr(C)]
struct Input {
    owner: usize,
    kind: u32,
    multiple: u32,
    overwrite: u32,
    title: *const u16,
    folder: *const u16,
    filename: *const u16,
    extension: *const u16,
    filters: *const Filter,
    count: usize,
}

unsafe extern "C" {
    fn domleaf_win_picker(
        input: *const Input,
        ready: extern "C" fn(*mut c_void, usize) -> i32,
        receive: extern "C" fn(*mut c_void, *const u16, usize),
        context: *mut c_void,
    ) -> i32;
    fn domleaf_win_cancel_picker(window: usize);
    fn domleaf_win_mime_extension(mime: *const u16, buffer: *mut u16, capacity: u32) -> i32;
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

pub(crate) fn mime_extension(mime: &str) -> Option<String> {
    let mut buffer = [0; 256];
    if unsafe {
        domleaf_win_mime_extension(
            wide(mime).as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    } == 0
    {
        return None;
    }
    let length = buffer.iter().position(|&ch| ch == 0)?;
    String::from_utf16(&buffer[..length])
        .ok()
        .map(|extension| extension.trim_start_matches('.').to_owned())
}

#[derive(Default)]
struct Control {
    canceled: bool,
    messages: usize,
}
pub(crate) struct Picker {
    control: Arc<Mutex<Control>>,
    _owner: Arc<dyn Window>,
}
impl Picker {
    pub(crate) fn start(
        window: Arc<dyn Window>,
        operation: u64,
        options: Options,
        shared: Arc<Shared>,
    ) -> Result<Self, String> {
        let handle = window.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Invalid Windows picker owner.".into());
        };
        let hwnd = handle.hwnd.get() as usize;
        let control = Arc::new(Mutex::new(Control::default()));
        let worker = control.clone();
        std::thread::Builder::new()
            .name("Domleaf file dialog".into())
            .spawn(move || {
                let result = pick(hwnd, options, worker);
                shared.picker_done(operation, result);
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            control,
            _owner: window,
        })
    }

    pub(crate) fn cancel(&self) {
        let mut control = self.control.lock().unwrap_or_else(PoisonError::into_inner);
        control.canceled = true;
        if control.messages != 0 {
            unsafe {
                domleaf_win_cancel_picker(control.messages);
            }
        }
    }
}

struct Context {
    control: Arc<Mutex<Control>>,
    paths: Vec<PathBuf>,
}
extern "C" fn ready(context: *mut c_void, messages: usize) -> i32 {
    let context = unsafe { &*context.cast::<Context>() };
    let mut state = context
        .control
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    state.messages = messages;
    i32::from(!state.canceled)
}
extern "C" fn receive(context: *mut c_void, path: *const u16, length: usize) {
    use std::os::windows::ffi::OsStringExt;
    let path = std::ffi::OsString::from_wide(unsafe { std::slice::from_raw_parts(path, length) });
    unsafe { &mut *context.cast::<Context>() }
        .paths
        .push(path.into());
}
fn pick(
    owner: usize,
    options: Options,
    control: Arc<Mutex<Control>>,
) -> Result<Vec<PathBuf>, CallError> {
    let strings = [
        options.title,
        options.folder,
        options.filename,
        options.extension,
    ]
    .map(|s| wide(&s));
    let names: Vec<_> = options
        .filters
        .into_iter()
        .map(|(name, pattern)| (wide(&name), wide(&pattern)))
        .collect();
    let filters: Vec<_> = names
        .iter()
        .map(|(name, pattern)| Filter {
            name: name.as_ptr(),
            pattern: pattern.as_ptr(),
        })
        .collect();
    let input = Input {
        owner,
        kind: options.kind,
        multiple: u32::from(options.multiple),
        overwrite: u32::from(options.overwrite),
        title: strings[0].as_ptr(),
        folder: strings[1].as_ptr(),
        filename: strings[2].as_ptr(),
        extension: strings[3].as_ptr(),
        filters: filters.as_ptr(),
        count: filters.len(),
    };
    let mut context = Context {
        control,
        paths: Vec::new(),
    };
    let hr = unsafe {
        domleaf_win_picker(
            &input,
            ready,
            receive,
            std::ptr::from_mut(&mut context).cast(),
        )
    };
    match hr as u32 {
        0x800704c7 => Ok(Vec::new()),
        _ if hr < 0 => Err(CallError {
            native_code: Some(i64::from(hr)),
            status: if hr as u32 == 0x80070005 {
                crate::DOMLEAF_STATUS_ACCESS_DENIED
            } else {
                crate::DOMLEAF_STATUS_PLATFORM_FAILURE
            },
            message: format!("File dialog failed (HRESULT {hr:#010x})."),
        }),
        _ => Ok(context.paths),
    }
}
