use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::{
    DETACHED, MESSAGE_WINDOW, WM_ENGINE_SIGNAL, Window, WindowContext, client_size, close_window,
    fail, keys, notify_closed, report_diagnostics, set_title, win32_error,
};
use crate::model::{apply_signals, callbacks};
use crate::{EngineAccess, NativeCallError};
use engine_core::{
    Cursor, InputEvent, Modifiers, NodeHandle, Point, PointerButton, PointerButtons, PointerId,
    PointerKind, UiEventKind, Viewport,
};
use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_CANDIDATEPOS, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, IACE_DEFAULT,
    IME_COMPOSITION_STRING, ISC_SHOWUICOMPOSITIONWINDOW, ImmAssociateContextEx,
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW, HTCAPTION, HTCLIENT,
    IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP, IDC_IBEAM, IDC_NO, IDC_SIZEALL,
    IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IDC_WAIT, IsZoomed, LoadCursorW,
    MINMAXINFO, PostMessageW, SPI_GETWHEELSCROLLLINES, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
    SWP_NOACTIVATE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursor,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, WHEEL_DELTA,
    WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT,
    WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS,
    WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1,
};

/// `WM_MOUSELEAVE`, declared here because the `windows` crate defines it under common controls.
const WM_MOUSELEAVE: u32 = 0x02a3;

/// The window procedure of every engine window and of the message window.
pub(super) unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: WM_NCCREATE carries the CREATESTRUCTW whose parameter is the window context.
        let create = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        // SAFETY: the window is being created on this thread.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize) };
    }
    // SAFETY: reads the context stored above.
    let context = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowContext;
    if context.is_null() {
        // SAFETY: default processing for messages before WM_NCCREATE.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    if message == WM_NCDESTROY {
        // SAFETY: the window owned the context; nothing reads it after this message.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(context.cast_mut()));
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
    }
    // SAFETY: the context lives until WM_NCDESTROY and its engine outlives its windows.
    let context = unsafe { &*context };
    let engine = unsafe { &*context.engine };
    let id = context.id.get();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        if id == MESSAGE_WINDOW {
            message_window(engine, message)
        } else if id == DETACHED {
            None
        } else {
            window_message(engine, id, hwnd, message, wparam, lparam)
        }
    }));
    match outcome {
        Ok(Some(result)) => result,
        // SAFETY: default processing for messages the engine does not handle.
        Ok(None) => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        Err(payload) => {
            // A panic must not unwind into the system; the engine stays unusable.
            std::mem::forget(payload);
            engine.poison();
            // SAFETY: ends the message loop of this thread.
            unsafe { windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(1) };
            LRESULT(0)
        }
    }
}

fn message_window(engine: &crate::Engine, message: u32) -> Option<LRESULT> {
    if message != WM_ENGINE_SIGNAL {
        return None;
    }
    // While the engine is busy the signals stay queued; the busy call wakes again when it ends.
    let Ok(mut access) = engine.enter() else {
        return Some(LRESULT(0));
    };
    let posted = engine.signals.take_posted();
    if let Err(error) = apply_signals(&mut access) {
        fail(&mut access, error);
    }
    invalidate_dirty(&mut access);
    let diagnostics = access.core.has_diagnostics();
    let callbacks = callbacks(&access);
    drop(access);
    if diagnostics {
        report_diagnostics(callbacks);
    }
    if posted
        && let Some(callbacks) = callbacks
        && let Some(dispatch_posted) = callbacks.dispatch_posted
    {
        // SAFETY: the function pointer and user data come from the application; no engine call
        // is running, so the application may use the whole ABI.
        unsafe { dispatch_posted(callbacks.user_data) };
    }
    Some(LRESULT(0))
}

/// Repaints windows whose documents changed through the model.
fn invalidate_dirty(access: &mut EngineAccess<'_>) {
    let windows: Vec<(HWND, engine_core::DocumentHandle)> = access
        .host
        .windows
        .values()
        .map(|window| (window.hwnd, window.document))
        .collect();
    for (hwnd, document) in windows {
        if access.core.needs_resolve(document).unwrap_or(true) {
            // SAFETY: the window is alive while the host lists it.
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
    }
}

fn window_message(
    engine: &crate::Engine,
    id: u64,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let Ok(mut access) = engine.enter() else {
        // A call is running further up this thread, for example a modal dialog opened by a
        // command. Painting and resizing are redone when that call ends; input goes nowhere.
        if matches!(message, WM_PAINT | WM_SIZE | WM_DPICHANGED) {
            engine.defer_paint();
        }
        return None;
    };
    let result = match handle(&mut access, id, hwnd, message, wparam, lparam) {
        Ok(result) => result,
        Err(error) => {
            fail(&mut access, error);
            Some(LRESULT(0))
        }
    };
    let closed = !access.host.closed.is_empty();
    let diagnostics = access.core.has_diagnostics();
    let callbacks = callbacks(&access);
    drop(access);
    if closed {
        notify_closed(engine);
    }
    if diagnostics {
        report_diagnostics(callbacks);
    }
    result
}

fn handle(
    access: &mut EngineAccess<'_>,
    id: u64,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Result<Option<LRESULT>, NativeCallError> {
    if !access.host.windows.contains_key(&id) {
        return Ok(None);
    }
    match message {
        WM_PAINT => {
            paint(access, id, hwnd)?;
            Ok(Some(LRESULT(0)))
        }
        WM_ERASEBKGND => Ok(Some(LRESULT(1))),
        WM_SIZE => {
            // SAFETY: the window is alive.
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            Ok(Some(LRESULT(0)))
        }
        WM_DPICHANGED => {
            // SAFETY: WM_DPICHANGED carries the suggested window rectangle.
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            // SAFETY: the window is alive.
            unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .map_err(|error| win32_error("window resize", &error))?;
            Ok(Some(LRESULT(0)))
        }
        WM_GETMINMAXINFO => {
            let window = &access.host.windows[&id];
            // SAFETY: the window is alive.
            let scale = f64::from(unsafe { GetDpiForWindow(hwnd) }.max(96)) / 96.0;
            // SAFETY: WM_GETMINMAXINFO carries a writable MINMAXINFO.
            let limits = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            if window.min_size.0 > 0 {
                limits.ptMinTrackSize.x = (f64::from(window.min_size.0) * scale).ceil() as i32;
            }
            if window.min_size.1 > 0 {
                limits.ptMinTrackSize.y = (f64::from(window.min_size.1) * scale).ceil() as i32;
            }
            Ok(Some(LRESULT(0)))
        }
        WM_CLOSE => {
            close_window(access, id)?;
            Ok(Some(LRESULT(0)))
        }
        WM_DESTROY => Ok(Some(LRESULT(0))),
        WM_NCHITTEST => hit_test(access, id, hwnd, message, wparam, lparam).map(Some),
        WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
            set_cursor(access.host.windows[&id].cursor);
            Ok(Some(LRESULT(1)))
        }
        WM_SETFOCUS => dispatch(access, id, InputEvent::FocusGained).map(|()| Some(LRESULT(0))),
        WM_KILLFOCUS => dispatch(access, id, InputEvent::FocusLost).map(|()| Some(LRESULT(0))),
        WM_MOUSEMOVE => {
            let window = access.host.windows.get_mut(&id);
            if let Some(window) = window
                && !window.tracking_leave
            {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: the structure is complete and the window is alive.
                window.tracking_leave = unsafe { TrackMouseEvent(&mut track) }.is_ok();
            }
            let event = pointer(
                access,
                id,
                lparam,
                PointerPhase::Move,
                PointerButton::Primary,
                wparam,
            )?;
            dispatch(access, id, event).map(|()| Some(LRESULT(0)))
        }
        WM_MOUSELEAVE => {
            if let Some(window) = access.host.windows.get_mut(&id) {
                window.tracking_leave = false;
            }
            let event = pointer(
                access,
                id,
                lparam,
                PointerPhase::Leave,
                PointerButton::Primary,
                wparam,
            )?;
            dispatch(access, id, event).map(|()| Some(LRESULT(0)))
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
            let button = button(message, wparam);
            // SAFETY: the window is alive.
            unsafe { SetCapture(hwnd) };
            if let Some(window) = access.host.windows.get_mut(&id) {
                window.buttons_down += 1;
            }
            let event = pointer(access, id, lparam, PointerPhase::Down, button, wparam)?;
            dispatch(access, id, event).map(|()| Some(LRESULT(0)))
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => {
            let button = button(message, wparam);
            if let Some(window) = access.host.windows.get_mut(&id) {
                window.buttons_down = window.buttons_down.saturating_sub(1);
            }
            let event = pointer(access, id, lparam, PointerPhase::Up, button, wparam)?;
            dispatch(access, id, event)?;
            if access
                .host
                .windows
                .get(&id)
                .is_some_and(|window| window.buttons_down == 0)
            {
                // SAFETY: releases the capture this window took.
                let _ = unsafe { ReleaseCapture() };
            }
            Ok(Some(LRESULT(0)))
        }
        WM_CAPTURECHANGED => {
            let lost_while_pressed = access
                .host
                .windows
                .get_mut(&id)
                .is_some_and(|window| std::mem::take(&mut window.buttons_down) > 0);
            if lost_while_pressed {
                let event = pointer(
                    access,
                    id,
                    lparam,
                    PointerPhase::Cancel,
                    PointerButton::Primary,
                    wparam,
                )?;
                dispatch(access, id, event)?;
            }
            Ok(Some(LRESULT(0)))
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let event = wheel(access, id, hwnd, message, wparam, lparam)?;
            dispatch(access, id, event).map(|()| Some(LRESULT(0)))
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let pressed = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
            let event = keys::key_event(wparam, lparam, pressed, modifiers());
            dispatch(access, id, event)?;
            // System keys keep their default meaning, such as Alt+F4 and the window menu.
            Ok(if matches!(message, WM_SYSKEYDOWN | WM_SYSKEYUP) {
                None
            } else {
                Some(LRESULT(0))
            })
        }
        WM_CHAR => {
            let unit = wparam.0 as u16;
            let text = {
                let window = access
                    .host
                    .windows
                    .get_mut(&id)
                    .map(|window| &mut window.high_surrogate);
                keys::character(window, unit)
            };
            if let Some(text) = text {
                dispatch(access, id, InputEvent::TextInput { text })?;
            }
            Ok(Some(LRESULT(0)))
        }
        WM_IME_SETCONTEXT => {
            // The document draws the composition itself.
            let lparam = LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
            // SAFETY: default processing with the adjusted flags.
            Ok(Some(unsafe {
                DefWindowProcW(hwnd, message, wparam, lparam)
            }))
        }
        WM_IME_STARTCOMPOSITION => {
            if let Some(window) = access.host.windows.get_mut(&id) {
                window.composing = true;
            }
            place_candidates(access, id)?;
            Ok(Some(LRESULT(0)))
        }
        WM_IME_COMPOSITION => {
            composition(access, id, hwnd, lparam)?;
            Ok(Some(LRESULT(0)))
        }
        WM_IME_ENDCOMPOSITION => {
            let was_composing = access
                .host
                .windows
                .get_mut(&id)
                .is_some_and(|window| std::mem::take(&mut window.composing));
            if was_composing {
                dispatch(access, id, InputEvent::ImeCancel)?;
            }
            Ok(Some(LRESULT(0)))
        }
        _ => Ok(None),
    }
}

/// Resizes the surface and viewport when the client size or the monitor scale changed.
pub(super) fn sync_size(
    access: &mut EngineAccess<'_>,
    window: &mut Window,
) -> Result<(), NativeCallError> {
    let (width, height) = client_size(window.hwnd)?;
    // SAFETY: the window is alive.
    let scale = f64::from(unsafe { GetDpiForWindow(window.hwnd) }.max(96)) / 96.0;
    if width == 0 || height == 0 || ((width, height) == window.physical && scale == window.scale) {
        return Ok(());
    }
    access.core.resize_surface(window.surface, width, height)?;
    access.core.set_viewport(
        window.document,
        Viewport::new(f64::from(width) / scale, f64::from(height) / scale, scale),
    )?;
    window.physical = (width, height);
    window.scale = scale;
    Ok(())
}

fn with_window<T>(
    access: &mut EngineAccess<'_>,
    id: u64,
    action: impl FnOnce(&mut EngineAccess<'_>, &mut Window) -> Result<T, NativeCallError>,
) -> Result<T, NativeCallError> {
    let mut window = access
        .host
        .windows
        .remove(&id)
        .ok_or_else(|| NativeCallError::invalid_handle("window"))?;
    let result = action(access, &mut window);
    access.host.windows.insert(id, window);
    result
}

fn paint(access: &mut EngineAccess<'_>, id: u64, hwnd: HWND) -> Result<(), NativeCallError> {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: the window is alive; EndPaint follows below.
    unsafe { BeginPaint(hwnd, &mut paint) };
    let result = with_window(access, id, |access, window| {
        apply_signals(access)?;
        sync_size(access, window)?;
        let document = window.document;
        if access.core.needs_resolve(document)? {
            let time = access.started.elapsed();
            access.core.resolve(document, time)?;
        }
        access.core.render_surface(document, window.surface)?;
        let redraw = shell_requests(access, window)?;
        if redraw || access.core.is_animating(document)? {
            // Presentation waits for the display refresh, so this paces animations to it.
            // SAFETY: the window is alive.
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
        Ok(())
    });
    // SAFETY: pairs the BeginPaint above.
    let _ = unsafe { EndPaint(hwnd, &paint) };
    result
}

/// Sends one input event to the document of a window, then handles window actions and requests.
fn dispatch(
    access: &mut EngineAccess<'_>,
    id: u64,
    event: InputEvent,
) -> Result<(), NativeCallError> {
    with_window(access, id, |access, window| {
        apply_signals(access)?;
        let document = window.document;
        if access.core.needs_resolve(document)? {
            let time = access.started.elapsed();
            access.core.resolve(document, time)?;
        }
        access.core.dispatch_input(document, event)?;
        let mut action = None;
        for event in access.core.drain_ui_events()? {
            if event.kind == UiEventKind::Click {
                action = access
                    .core
                    .closest_attribute(document, event.target, "data-window-action")?
                    .or(action);
            }
        }
        shell_requests(access, window)?;
        // SAFETY: the window is alive.
        let _ = unsafe { InvalidateRect(Some(window.hwnd), None, false) };
        if let Some(action) = action {
            window_action(window.hwnd, &action);
        }
        Ok(())
    })
}

fn window_action(hwnd: HWND, action: &str) {
    // SAFETY: the window is alive; these calls only change its state or post a message.
    unsafe {
        match action {
            "minimize" => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            "maximize" => {
                let show = if IsZoomed(hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                };
                let _ = ShowWindow(hwnd, show);
            }
            "close" => {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

/// Applies the requests of the document; returns whether it asked for another frame.
fn shell_requests(
    access: &mut EngineAccess<'_>,
    window: &mut Window,
) -> Result<bool, NativeCallError> {
    let requests = access.core.take_shell_requests(window.document)?;
    if let Some(cursor) = requests.cursor {
        window.cursor = cursor;
        set_cursor(cursor);
    }
    if let Some(enabled) = requests.ime_enabled {
        // SAFETY: the window is alive; a null context disables the input method for it.
        unsafe {
            if enabled {
                let _ = ImmAssociateContextEx(window.hwnd, Default::default(), IACE_DEFAULT);
            } else {
                let _ = ImmAssociateContextEx(window.hwnd, Default::default(), 0);
            }
        }
    }
    if let Some(area) = requests.ime_area {
        window.ime_area = Some(area);
        if window.composing {
            candidates(access, window)?;
        }
    }
    if let Some(text) = requests.clipboard_text {
        write_clipboard(window.hwnd, &text);
    }
    if requests.clipboard_requested
        && let Some(text) = read_clipboard(window.hwnd)
    {
        access
            .core
            .dispatch_input(window.document, InputEvent::TextInput { text })?;
    }
    if let Some(title) = requests.title {
        set_title(window.hwnd, &title);
    }
    Ok(requests.redraw)
}

fn set_cursor(cursor: Cursor) {
    let name = match cursor {
        Cursor::None => {
            // SAFETY: hiding the cursor has no preconditions.
            unsafe { SetCursor(None) };
            return;
        }
        Cursor::Pointer | Cursor::Grab | Cursor::Grabbing => IDC_HAND,
        Cursor::Text | Cursor::VerticalText => IDC_IBEAM,
        Cursor::Wait => IDC_WAIT,
        Cursor::Progress => IDC_APPSTARTING,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::Help => IDC_HELP,
        Cursor::Move | Cursor::AllScroll => IDC_SIZEALL,
        Cursor::NotAllowed | Cursor::NoDrop => IDC_NO,
        Cursor::EwResize | Cursor::EResize | Cursor::WResize | Cursor::ColResize => IDC_SIZEWE,
        Cursor::NsResize | Cursor::NResize | Cursor::SResize | Cursor::RowResize => IDC_SIZENS,
        Cursor::NeswResize | Cursor::NeResize | Cursor::SwResize => IDC_SIZENESW,
        Cursor::NwseResize | Cursor::NwResize | Cursor::SeResize => IDC_SIZENWSE,
        // Windows has no system cursor for these keywords.
        Cursor::Default
        | Cursor::ContextMenu
        | Cursor::Cell
        | Cursor::Alias
        | Cursor::Copy
        | Cursor::ZoomIn
        | Cursor::ZoomOut => IDC_ARROW,
    };
    // SAFETY: loads a system cursor.
    if let Ok(cursor) = unsafe { LoadCursorW(None, name) } {
        // SAFETY: shows a system cursor.
        unsafe { SetCursor(Some(cursor)) };
    }
}

/// Copies text to the clipboard. The clipboard may be held by another application; the copy is
/// then lost, as with any Windows application.
fn write_clipboard(hwnd: HWND, text: &str) {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: standard clipboard sequence; every handle is checked before use and the memory is
    // owned by the clipboard after SetClipboardData succeeds.
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let target = GlobalLock(memory).cast::<u16>();
            if !target.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(
                    u32::from(CF_UNICODETEXT.0),
                    Some(windows::Win32::Foundation::HANDLE(memory.0)),
                );
            }
        }
        let _ = CloseClipboard();
    }
}

fn read_clipboard(hwnd: HWND) -> Option<String> {
    // SAFETY: standard clipboard sequence; the data is read only while it is locked.
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let text = GetClipboardData(u32::from(CF_UNICODETEXT.0))
            .ok()
            .and_then(|data| {
                let memory = HGLOBAL(data.0);
                let source = GlobalLock(memory).cast::<u16>();
                if source.is_null() {
                    return None;
                }
                let mut length = 0;
                while *source.add(length) != 0 {
                    length += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(source, length));
                let _ = GlobalUnlock(memory);
                Some(text)
            });
        let _ = CloseClipboard();
        text
    }
}

#[derive(Clone, Copy)]
enum PointerPhase {
    Move,
    Down,
    Up,
    Cancel,
    Leave,
}

fn button(message: u32, wparam: WPARAM) -> PointerButton {
    match message {
        WM_RBUTTONDOWN | WM_RBUTTONUP => PointerButton::Secondary,
        WM_MBUTTONDOWN | WM_MBUTTONUP => PointerButton::Auxiliary,
        WM_XBUTTONDOWN | WM_XBUTTONUP if ((wparam.0 >> 16) & 0xffff) as u16 == XBUTTON1 => {
            PointerButton::Back
        }
        WM_XBUTTONDOWN | WM_XBUTTONUP => PointerButton::Forward,
        _ => PointerButton::Primary,
    }
}

fn modifiers() -> Modifiers {
    // SAFETY: reads the keyboard state of this thread.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    Modifiers {
        shift: down(VK_SHIFT.0),
        control: down(VK_CONTROL.0),
        alt: down(VK_MENU.0),
        meta: down(VK_LWIN.0) || down(VK_RWIN.0),
    }
}

/// Converts client pixels to document coordinates.
fn document_point(
    access: &EngineAccess<'_>,
    id: u64,
    x: i32,
    y: i32,
) -> Result<Point, NativeCallError> {
    let window = &access.host.windows[&id];
    let scroll = access.core.viewport_scroll(window.document)?;
    Ok(Point::new(
        f64::from(x) / window.scale + scroll.x,
        f64::from(y) / window.scale + scroll.y,
    ))
}

fn signed_low(value: isize) -> i32 {
    i32::from((value & 0xffff) as u16 as i16)
}

fn signed_high(value: isize) -> i32 {
    i32::from(((value >> 16) & 0xffff) as u16 as i16)
}

fn pointer(
    access: &EngineAccess<'_>,
    id: u64,
    lparam: LPARAM,
    phase: PointerPhase,
    button: PointerButton,
    wparam: WPARAM,
) -> Result<InputEvent, NativeCallError> {
    let position = document_point(access, id, signed_low(lparam.0), signed_high(lparam.0))?;
    let flags = wparam.0 as u32;
    let buttons = PointerButtons {
        primary: flags & 0x0001 != 0,
        secondary: flags & 0x0002 != 0,
        auxiliary: flags & 0x0010 != 0,
        back: flags & 0x0020 != 0,
        forward: flags & 0x0040 != 0,
    };
    let modifiers = modifiers();
    let (id, kind, is_primary) = (PointerId(1), PointerKind::Mouse, true);
    Ok(match phase {
        PointerPhase::Move => InputEvent::PointerMove {
            id,
            kind,
            is_primary,
            position,
            buttons,
            modifiers,
        },
        PointerPhase::Down => InputEvent::PointerDown {
            id,
            kind,
            is_primary,
            position,
            button,
            buttons,
            modifiers,
        },
        PointerPhase::Up => InputEvent::PointerUp {
            id,
            kind,
            is_primary,
            position,
            button,
            buttons,
            modifiers,
        },
        PointerPhase::Cancel => InputEvent::PointerCancel {
            id,
            kind,
            is_primary,
            position,
            buttons,
            modifiers,
        },
        PointerPhase::Leave => InputEvent::PointerLeave {
            id,
            kind,
            is_primary,
            position,
            buttons,
            modifiers,
        },
    })
}

/// One wheel line scrolls 16 CSS pixels; the number of lines per notch is the system setting.
const WHEEL_LINE: f64 = 16.0;

fn wheel(
    access: &EngineAccess<'_>,
    id: u64,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Result<InputEvent, NativeCallError> {
    // Wheel messages carry screen coordinates.
    let mut point = POINT {
        x: signed_low(lparam.0),
        y: signed_high(lparam.0),
    };
    // SAFETY: the window is alive and the point is a valid in-out value.
    let _ = unsafe { ScreenToClient(hwnd, &mut point) };
    let position = document_point(access, id, point.x, point.y)?;
    let notches = f64::from(signed_high(wparam.0 as isize)) / f64::from(WHEEL_DELTA);
    let mut lines: u32 = 3;
    // SAFETY: reads a system setting into a valid u32.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            Some((&raw mut lines).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let distance = notches * f64::from(lines) * WHEEL_LINE;
    // A positive vertical delta scrolls up; a positive horizontal delta scrolls right.
    let (delta_x, delta_y) = if message == WM_MOUSEHWHEEL {
        (-distance, 0.0)
    } else {
        (0.0, distance)
    };
    Ok(InputEvent::Wheel {
        position,
        delta_x,
        delta_y,
        modifiers: modifiers(),
    })
}

fn hit_test(
    access: &mut EngineAccess<'_>,
    id: u64,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Result<LRESULT, NativeCallError> {
    // SAFETY: default hit testing finds the borders and the client area.
    let system = unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    let window = &access.host.windows[&id];
    if !window.custom_chrome || system.0 as u32 != HTCLIENT {
        return Ok(system);
    }
    let document = window.document;
    if access.core.needs_resolve(document)? {
        return Ok(system);
    }
    let mut point = POINT {
        x: signed_low(lparam.0),
        y: signed_high(lparam.0),
    };
    // SAFETY: the window is alive and the point is a valid in-out value.
    let _ = unsafe { ScreenToClient(hwnd, &mut point) };
    let position = document_point(access, id, point.x, point.y)?;
    let Some(top) = access.core.hit_test(document, position)?.first().copied() else {
        return Ok(system);
    };
    let drag = region(access, document, top)?;
    Ok(if drag {
        LRESULT(HTCAPTION as isize)
    } else {
        system
    })
}

/// Whether a node is in a drag region: `data-window-drag` without a `data-window-action` closer
/// to it.
fn region(
    access: &EngineAccess<'_>,
    document: engine_core::DocumentHandle,
    node: NodeHandle,
) -> Result<bool, NativeCallError> {
    if access
        .core
        .closest_attribute(document, node, "data-window-action")?
        .is_some()
    {
        return Ok(false);
    }
    Ok(access
        .core
        .closest_attribute(document, node, "data-window-drag")?
        .is_some())
}

fn place_candidates(access: &mut EngineAccess<'_>, id: u64) -> Result<(), NativeCallError> {
    with_window(access, id, |access, window| candidates(access, window))
}

/// Moves the input method candidate list below the caret.
fn candidates(access: &mut EngineAccess<'_>, window: &Window) -> Result<(), NativeCallError> {
    let Some(area) = window.ime_area else {
        return Ok(());
    };
    let scroll = access.core.viewport_scroll(window.document)?;
    let form = CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: CFS_CANDIDATEPOS,
        ptCurrentPos: POINT {
            x: ((area.origin.x - scroll.x) * window.scale).round() as i32,
            y: ((area.origin.y + area.size.height - scroll.y) * window.scale).round() as i32,
        },
        rcArea: RECT::default(),
    };
    // SAFETY: the window is alive; the context is released below.
    unsafe {
        let context = ImmGetContext(window.hwnd);
        if !context.is_invalid() {
            let _ = ImmSetCandidateWindow(context, &form);
            let _ = ImmReleaseContext(window.hwnd, context);
        }
    }
    Ok(())
}

/// Reads one composition string of the input method context.
fn composition_string(hwnd: HWND, kind: IME_COMPOSITION_STRING) -> Option<Vec<u16>> {
    // SAFETY: the window is alive; the buffer is sized from the first call.
    unsafe {
        let context = ImmGetContext(hwnd);
        if context.is_invalid() {
            return None;
        }
        let bytes = ImmGetCompositionStringW(context, kind, None, 0);
        let mut units = vec![0u16; usize::try_from(bytes).unwrap_or(0) / 2];
        if !units.is_empty() {
            ImmGetCompositionStringW(
                context,
                kind,
                Some(units.as_mut_ptr().cast::<c_void>()),
                bytes as u32,
            );
        }
        let cursor = if kind == GCS_CURSORPOS {
            Some(ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0))
        } else {
            None
        };
        let _ = ImmReleaseContext(hwnd, context);
        match cursor {
            Some(position) => Some(vec![u16::try_from(position.max(0)).unwrap_or(0)]),
            None => Some(units),
        }
    }
}

fn composition(
    access: &mut EngineAccess<'_>,
    id: u64,
    hwnd: HWND,
    lparam: LPARAM,
) -> Result<(), NativeCallError> {
    let flags = lparam.0 as u32;
    if flags & GCS_RESULTSTR.0 != 0
        && let Some(units) = composition_string(hwnd, GCS_RESULTSTR)
    {
        if let Some(window) = access.host.windows.get_mut(&id) {
            window.composing = false;
        }
        let text = String::from_utf16_lossy(&units);
        dispatch(access, id, InputEvent::ImeCommit { text })?;
    }
    if flags & GCS_COMPSTR.0 != 0
        && let Some(units) = composition_string(hwnd, GCS_COMPSTR)
    {
        if let Some(window) = access.host.windows.get_mut(&id) {
            window.composing = true;
        }
        let cursor = composition_string(hwnd, GCS_CURSORPOS)
            .and_then(|cursor| cursor.first().copied())
            .map_or(units.len(), usize::from)
            .min(units.len());
        let text = String::from_utf16_lossy(&units);
        // The caret position is in UTF-16 units; the core expects a UTF-8 byte offset.
        let caret = String::from_utf16_lossy(&units[..cursor]).len();
        let event = if text.is_empty() {
            InputEvent::ImeCancel
        } else {
            InputEvent::ImePreedit {
                text,
                selection: Some((caret, caret)),
            }
        };
        dispatch(access, id, event)?;
    }
    Ok(())
}
