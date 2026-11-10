//! Win32 windows that show documents, and the message loop that drives them.

mod keys;
mod window;

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::ptr;
use std::sync::Once;
use std::sync::atomic::Ordering;

use engine_core::{Cursor, DocumentHandle, SurfaceHandle};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
    GetSystemMetricsForDpi, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CW_USEDEFAULT, CreateWindowExW, DestroyIcon, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, HICON, HWND_MESSAGE, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    LR_LOADFROMFILE, LoadImageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, PostMessageW, PostQuitMessage, QS_ALLINPUT, RegisterClassExW, SM_CXICON,
    SM_CXSMICON, SW_SHOW, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW,
    SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_APP, WM_QUIT, WM_SETICON, WNDCLASSEXW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::document::document;
use crate::model::{EngineHostCallbacks, Signals, callbacks};
use crate::{
    Engine, EngineAccess, EngineStringView, NativeCallError, borrow_engine, read_optional_utf8,
    read_sized, require_output, run_ffi_call, write_output,
};

pub const ENGINE_CHROME_NATIVE: u32 = 0;
pub const ENGINE_CHROME_CUSTOM: u32 = 1;

/// Options of a window; sizes are CSS pixels and scale with the monitor.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EngineWindowOptions {
    pub size: u32,
    pub title: EngineStringView,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    pub chrome: u32,
    pub resizable: u8,
    pub maximized: u8,
    /// Path of an `.ico` file, or empty.
    pub icon_path: EngineStringView,
}

/// Posted to the message window for model changes and `engine_wake`.
const WM_ENGINE_SIGNAL: u32 = WM_APP + 1;

const WINDOW_CLASS: PCWSTR = w!("LavretDocumentWindow");
const MESSAGE_CLASS: PCWSTR = w!("LavretMessageWindow");
/// The id of the message window in its context.
const MESSAGE_WINDOW: u64 = 0;
/// The id a window context gets once the window was removed from the host.
const DETACHED: u64 = u64::MAX;

/// What a window procedure needs to find its engine and window.
pub(crate) struct WindowContext {
    engine: *const Engine,
    id: Cell<u64>,
}

/// One window showing one document.
pub(crate) struct Window {
    hwnd: HWND,
    context: *const WindowContext,
    document: DocumentHandle,
    surface: SurfaceHandle,
    /// Physical client size the surface and viewport were last sized for.
    physical: (u32, u32),
    scale: f64,
    custom_chrome: bool,
    min_size: (i32, i32),
    cursor: Cursor,
    tracking_leave: bool,
    buttons_down: u32,
    high_surrogate: Option<u16>,
    composing: bool,
    ime_area: Option<engine_core::Rect>,
    icons: [Option<HICON>; 2],
}

/// The windows of one engine.
#[derive(Default)]
pub(crate) struct Host {
    message_window: Option<HWND>,
    windows: HashMap<u64, Window>,
    next_window: u64,
    running: bool,
    failure: Option<NativeCallError>,
    /// Windows closed during the current call; the application hears of them after the call.
    closed: Vec<u64>,
}

impl Host {
    pub(crate) fn invalidate_all(&self) {
        for window in self.windows.values() {
            // SAFETY: the window is alive while the host lists it.
            let _ = unsafe { InvalidateRect(Some(window.hwnd), None, false) };
        }
    }
}

/// Posts a message to the engine thread if the message window exists. Any thread may call it.
pub(crate) fn wake(signals: &Signals) {
    let window = signals.wake_window.load(Ordering::Acquire);
    if window != 0 {
        // SAFETY: posting a message to a window of another thread is thread-safe. If the window
        // was destroyed meanwhile, the post fails and the signal waits for the next message.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(window as *mut c_void)),
                WM_ENGINE_SIGNAL,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

fn instance() -> Result<HINSTANCE, NativeCallError> {
    // SAFETY: querying the module of the running process has no preconditions.
    unsafe { GetModuleHandleW(None) }
        .map(Into::into)
        .map_err(|error| win32_error("module handle", &error))
}

pub(crate) fn win32_error(stage: &str, error: &windows::core::Error) -> NativeCallError {
    NativeCallError {
        status: crate::ENGINE_STATUS_UNSUPPORTED_OPERATION,
        message: format!("{stage} failed: {error}"),
    }
}

fn register_classes() -> Result<(), NativeCallError> {
    static REGISTER: Once = Once::new();
    let instance = instance()?;
    let mut result = Ok(());
    REGISTER.call_once(|| {
        for (name, style) in [
            (WINDOW_CLASS, CS_DBLCLKS),
            (MESSAGE_CLASS, Default::default()),
        ] {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style,
                lpfnWndProc: Some(window::window_procedure),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            // SAFETY: the class structure is complete and the strings are static.
            if unsafe { RegisterClassExW(&class) } == 0 {
                result = Err(NativeCallError::invalid(
                    "the window class could not be registered",
                ));
            }
        }
    });
    result
}

/// Creates the message-only window that receives wake-ups from other threads.
fn ensure_message_window(access: &mut EngineAccess<'_>) -> Result<(), NativeCallError> {
    if access.host.message_window.is_some() {
        return Ok(());
    }
    register_classes()?;
    let context = Box::into_raw(Box::new(WindowContext {
        engine: access.engine(),
        id: Cell::new(MESSAGE_WINDOW),
    }));
    // SAFETY: the class is registered and the context outlives the window, which frees it.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            MESSAGE_CLASS,
            PCWSTR::null(),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance()?),
            Some(context.cast::<c_void>().cast_const()),
        )
    }
    .map_err(|error| {
        // SAFETY: the window was not created, so the context is still owned here.
        drop(unsafe { Box::from_raw(context) });
        win32_error("message window creation", &error)
    })?;
    access.host.message_window = Some(hwnd);
    access
        .engine()
        .signals
        .wake_window
        .store(hwnd.0 as isize, Ordering::Release);
    // Signals that arrived before the window existed.
    wake(&access.engine().signals);
    Ok(())
}

fn window_style(options: &EngineWindowOptions) -> WINDOW_STYLE {
    let resizable = options.resizable != 0;
    if options.chrome == ENGINE_CHROME_CUSTOM {
        let mut style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX;
        if resizable {
            style |= WS_THICKFRAME | WS_MAXIMIZEBOX;
        }
        style
    } else if resizable {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_OVERLAPPEDWINDOW & !WS_THICKFRAME & !WS_MAXIMIZEBOX
    }
}

fn create_window(
    access: &mut EngineAccess<'_>,
    document: DocumentHandle,
    options: &EngineWindowOptions,
) -> Result<u64, NativeCallError> {
    if options.width <= 0 || options.height <= 0 {
        return Err(NativeCallError::invalid(
            "window width and height must be positive",
        ));
    }
    if options.chrome != ENGINE_CHROME_NATIVE && options.chrome != ENGINE_CHROME_CUSTOM {
        return Err(NativeCallError::invalid("unknown window chrome"));
    }
    // SAFETY: the views are valid for the call by the exported function contract.
    let title = unsafe { read_optional_utf8(options.title)? }.unwrap_or_default();
    // SAFETY: as above.
    let icon_path = unsafe { read_optional_utf8(options.icon_path)? };
    ensure_message_window(access)?;
    access.core.needs_resolve(document)?;

    access.host.next_window += 1;
    let id = access.host.next_window;
    let style = window_style(options);
    let context = Box::into_raw(Box::new(WindowContext {
        engine: access.engine(),
        id: Cell::new(DETACHED),
    }));
    let title = HSTRING::from(title.as_str());
    // Lavret windows are per-monitor DPI aware without changing the awareness of the process.
    // SAFETY: switching the awareness of this thread around window creation is supported.
    let previous =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // SAFETY: the class is registered and the context outlives the window, which frees it.
    let created = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            WINDOW_CLASS,
            &title,
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            options.width,
            options.height,
            None,
            None,
            Some(instance()?),
            Some(context.cast::<c_void>().cast_const()),
        )
    };
    // SAFETY: restores the awareness this thread had before.
    unsafe { SetThreadDpiAwarenessContext(previous) };
    let hwnd = created.map_err(|error| {
        // SAFETY: the window was not created, so the context is still owned here.
        drop(unsafe { Box::from_raw(context) });
        win32_error("window creation", &error)
    })?;

    match attach_window(
        access, id, hwnd, context, document, options, style, icon_path,
    ) {
        Ok(()) => Ok(id),
        Err(error) => {
            // SAFETY: the window belongs to this thread; its context is freed on WM_NCDESTROY.
            let _ = unsafe { DestroyWindow(hwnd) };
            Err(error)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_window(
    access: &mut EngineAccess<'_>,
    id: u64,
    hwnd: HWND,
    context: *const WindowContext,
    document: DocumentHandle,
    options: &EngineWindowOptions,
    style: WINDOW_STYLE,
    icon_path: Option<String>,
) -> Result<(), NativeCallError> {
    // SAFETY: the window is alive.
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let scale = f64::from(dpi) / 96.0;
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: (f64::from(options.width) * scale).round() as i32,
        bottom: (f64::from(options.height) * scale).round() as i32,
    };
    // SAFETY: the rectangle is a valid output.
    unsafe { AdjustWindowRectExForDpi(&mut frame, style, false, WINDOW_EX_STYLE::default(), dpi) }
        .map_err(|error| win32_error("window size", &error))?;
    // SAFETY: the window is alive.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            frame.right - frame.left,
            frame.bottom - frame.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|error| win32_error("window size", &error))?;

    let (width, height) = client_size(hwnd)?;
    let window_handle = NonZeroIsize::new(hwnd.0 as isize)
        .ok_or_else(|| NativeCallError::invalid("the window handle is null"))?;
    // SAFETY: the host destroys the surface before the window.
    let surface = unsafe {
        access
            .core
            .create_win32_surface(window_handle, width.max(1), height.max(1))?
    };
    let icons = match icon_path {
        Some(path) => load_icons(hwnd, &path, dpi),
        None => [None, None],
    };
    let mut window = Window {
        hwnd,
        context,
        document,
        surface,
        physical: (0, 0),
        scale,
        custom_chrome: options.chrome == ENGINE_CHROME_CUSTOM,
        min_size: (options.min_width.max(0), options.min_height.max(0)),
        cursor: Cursor::Default,
        tracking_leave: false,
        buttons_down: 0,
        high_surrogate: None,
        composing: false,
        ime_area: None,
        icons,
    };
    window::sync_size(access, &mut window)?;
    access.host.windows.insert(id, window);
    // SAFETY: the context is live until WM_NCDESTROY.
    unsafe { &*context }.id.set(id);
    let show = if options.maximized != 0 {
        SW_SHOWMAXIMIZED
    } else {
        SW_SHOW
    };
    // SAFETY: the window is alive.
    let _ = unsafe { ShowWindow(hwnd, show) };
    Ok(())
}

pub(crate) fn client_size(hwnd: HWND) -> Result<(u32, u32), NativeCallError> {
    let mut client = RECT::default();
    // SAFETY: the window is alive and the rectangle is a valid output.
    unsafe { GetClientRect(hwnd, &mut client) }
        .map_err(|error| win32_error("client size", &error))?;
    Ok((
        u32::try_from(client.right - client.left).unwrap_or(0),
        u32::try_from(client.bottom - client.top).unwrap_or(0),
    ))
}

/// Loads the window icons; a missing or invalid file leaves the class icon.
fn load_icons(hwnd: HWND, path: &str, dpi: u32) -> [Option<HICON>; 2] {
    let path = HSTRING::from(path);
    let mut icons = [None, None];
    for (index, (metric, kind)) in [(SM_CXSMICON, ICON_SMALL), (SM_CXICON, ICON_BIG)]
        .into_iter()
        .enumerate()
    {
        // SAFETY: reads a system metric.
        let size = unsafe { GetSystemMetricsForDpi(metric, dpi) };
        // SAFETY: the path is a valid wide string.
        let Ok(icon) =
            (unsafe { LoadImageW(None, &path, IMAGE_ICON, size, size, LR_LOADFROMFILE) })
        else {
            continue;
        };
        let icon = HICON(icon.0);
        // SAFETY: the window is alive and owns nothing else under this icon slot.
        unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(kind as usize)),
                Some(LPARAM(icon.0 as isize)),
            )
        };
        icons[index] = Some(icon);
    }
    icons
}

/// Removes a window from the host and destroys it. The application hears of it after the call.
pub(crate) fn close_window(access: &mut EngineAccess<'_>, id: u64) -> Result<(), NativeCallError> {
    let Some(window) = access.host.windows.remove(&id) else {
        return Err(NativeCallError::invalid_handle("window"));
    };
    let surface = access.core.destroy_surface(window.surface);
    // SAFETY: the context lives until WM_NCDESTROY, which DestroyWindow sends below.
    unsafe { &*window.context }.id.set(DETACHED);
    for icon in window.icons.into_iter().flatten() {
        // SAFETY: the host loaded this icon and nothing else owns it.
        let _ = unsafe { DestroyIcon(icon) };
    }
    // SAFETY: the window belongs to this thread.
    unsafe { DestroyWindow(window.hwnd) }
        .map_err(|error| win32_error("window destruction", &error))?;
    access.host.closed.push(id);
    if access.host.windows.is_empty() && access.host.running {
        // SAFETY: ends the message loop of this thread.
        unsafe { PostQuitMessage(0) };
    }
    surface.map_err(Into::into)
}

/// Destroys every window and the message window when the engine is freed.
pub(crate) fn destroy_all(access: &mut EngineAccess<'_>) {
    let ids: Vec<u64> = access.host.windows.keys().copied().collect();
    for id in ids {
        // The engine is going away; a failing destruction leaves nothing to report to.
        let _ = close_window(access, id);
    }
    access.host.closed.clear();
    if let Some(hwnd) = access.host.message_window.take() {
        access
            .engine()
            .signals
            .wake_window
            .store(0, Ordering::Release);
        // SAFETY: the message window belongs to this thread.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

/// Tells the application about closed windows; runs after the engine call has ended.
pub(crate) fn notify_closed(engine: &Engine) {
    let Ok(mut access) = engine.enter() else {
        return;
    };
    let closed = std::mem::take(&mut access.host.closed);
    let callbacks = callbacks(&access);
    drop(access);
    if let Some(callbacks) = callbacks
        && let Some(window_closed) = callbacks.window_closed
    {
        for id in closed {
            // SAFETY: the function pointer and user data come from the application.
            unsafe { window_closed(callbacks.user_data, id) };
        }
    }
}

/// Tells the application that diagnostics are waiting; runs after the engine call has ended.
pub(crate) fn report_diagnostics(callbacks: Option<EngineHostCallbacks>) {
    if let Some(callbacks) = callbacks
        && let Some(diagnostics_available) = callbacks.diagnostics_available
    {
        // SAFETY: the function pointer and user data come from the application.
        unsafe { diagnostics_available(callbacks.user_data) };
    }
}

/// Records a failure of the message loop and ends it.
pub(crate) fn fail(access: &mut EngineAccess<'_>, error: NativeCallError) {
    if access.host.failure.is_none() {
        access.host.failure = Some(error);
    }
    if access.host.running {
        // SAFETY: ends the message loop of this thread.
        unsafe { PostQuitMessage(1) };
    }
}

pub(crate) fn set_title(hwnd: HWND, title: &str) {
    // SAFETY: the window is alive and the title is a valid wide string.
    let _ = unsafe { SetWindowTextW(hwnd, &HSTRING::from(title)) };
}

fn take_failure(engine: &Engine) -> Result<(), NativeCallError> {
    let mut access = engine.enter()?;
    access.host.running = false;
    match access.host.failure.take() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

/// Reads the engine pointer for loop functions, which must not hold the engine while
/// dispatching, because window procedures enter it themselves.
///
/// # Safety
///
/// `engine` must be null or a live pointer returned by `engine_new`.
unsafe fn loop_engine<'engine>(engine: *mut Engine) -> Result<&'engine Engine, NativeCallError> {
    if engine.is_null() {
        return Err(NativeCallError::invalid("engine pointer is null"));
    }
    // SAFETY: required by the function contract; calls share the engine.
    let engine = unsafe { &*engine };
    let mut access = engine.enter()?;
    access.host.running = true;
    Ok(engine)
}

/// # Safety
///
/// `options` must point to an `EngineWindowOptions` of at least `options->size` bytes whose
/// views are valid for the call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_window_create(
    engine: *mut Engine,
    document_handle: u64,
    options: *const EngineWindowOptions,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let defaults = EngineWindowOptions {
            size: size_of::<EngineWindowOptions>() as u32,
            title: EngineStringView {
                data: ptr::null(),
                length: 0,
            },
            width: 0,
            height: 0,
            min_width: 0,
            min_height: 0,
            chrome: ENGINE_CHROME_NATIVE,
            resizable: 1,
            maximized: 0,
            icon_path: EngineStringView {
                data: ptr::null(),
                length: 0,
            },
        };
        // SAFETY: required by the function contract.
        let options = unsafe { read_sized(options, defaults, "window options")? };
        let id = create_window(&mut engine, document(document_handle)?, &options)?;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, id) };
        Ok(())
    })
}

/// Destroys a window; `window_closed` reports it after this call returns.
///
/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_window_destroy(engine: *mut Engine, window: u64) -> u32 {
    let status = run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut access = unsafe { borrow_engine(engine)? };
        close_window(&mut access, window)
    });
    if status == crate::ENGINE_STATUS_OK {
        // SAFETY: the pointer is live by the function contract.
        notify_closed(unsafe { &*engine });
    }
    status
}

/// Runs the message loop until every window is closed or a window fails.
///
/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_run(engine: *mut Engine) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let engine = unsafe { loop_engine(engine)? };
        if engine.enter()?.host.windows.is_empty() {
            return take_failure(engine);
        }
        let mut message = MSG::default();
        // SAFETY: standard message loop on the thread that owns the windows.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
            // SAFETY: the message came from GetMessageW.
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        take_failure(engine)
    })
}

/// Processes pending messages, waiting up to `timeout_ms` for the first one, for applications
/// that run their own loop. Writes the number of open windows.
///
/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`; `open_windows` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_pump(
    engine: *mut Engine,
    timeout_ms: u32,
    open_windows: *mut u32,
) -> u32 {
    run_ffi_call(engine, || {
        require_output(open_windows)?;
        // SAFETY: required by the function contract.
        let engine = unsafe { loop_engine(engine)? };
        // SAFETY: waits on the message queue of this thread.
        unsafe { MsgWaitForMultipleObjectsEx(None, timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        let mut message = MSG::default();
        // SAFETY: standard message pumping on the thread that owns the windows.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.message == WM_QUIT {
                break;
            }
            // SAFETY: the message came from PeekMessageW.
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        take_failure(engine)?;
        let count = engine.enter()?.host.windows.len() as u32;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(open_windows, count) };
        Ok(())
    })
}
