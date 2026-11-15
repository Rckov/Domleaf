use std::ffi::c_void;
use std::thread::{self, ThreadId};

use domleaf_core::{DomAccess, Event};

use crate::{
    CallError, EngineBytes, EngineStringView, DOMLEAF_STATUS_WRONG_THREAD, call, read_text,
};

pub struct EngineDocument {
    access: *mut c_void,
    thread: ThreadId,
}

#[repr(C)]
pub struct EngineNodes {
    pub data: *mut u64,
    pub length: usize,
}

#[repr(C)]
pub struct EnginePoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
pub struct EngineRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
pub struct EngineEvent {
    pub event_type: EngineStringView,
    pub key: EngineStringView,
    pub code: EngineStringView,
    pub text: EngineStringView,
    pub value: EngineStringView,
    pub target: u64,
    pub current_target: u64,
    pub pointer_id: u64,
    pub modifiers: u32,
    pub location: u32,
    pub pointer_type: u32,
    pub buttons: u32,
    pub delta_mode: u32,
    pub button: i32,
    pub client_x: f64,
    pub client_y: f64,
    pub page_x: f64,
    pub page_y: f64,
    pub screen_x: f64,
    pub screen_y: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub delta_x: f64,
    pub delta_y: f64,
    pub pressure: f64,
    pub tangential_pressure: f64,
    pub tilt_x: f64,
    pub tilt_y: f64,
    pub twist: f64,
    pub altitude: f64,
    pub azimuth: f64,
    pub cancelable: u8,
    pub default_prevented: u8,
    pub repeat: u8,
    pub is_composing: u8,
    pub is_primary: u8,
}

impl EngineEvent {
    pub(crate) fn new(event: &Event) -> Self {
        let view = |value: &str| EngineStringView {
            data: value.as_ptr(),
            length: value.len(),
        };
        Self {
            event_type: view(event.name), key: view(&event.key), code: view(&event.code),
            text: view(&event.text), value: view(&event.value),
            target: event.target, current_target: event.current_target, pointer_id: event.pointer_id,
            modifiers: event.modifiers, location: event.location, pointer_type: event.pointer_type,
            buttons: event.buttons, delta_mode: event.delta_mode, button: event.button,
            client_x: event.client_x, client_y: event.client_y, page_x: event.page_x, page_y: event.page_y,
            screen_x: event.screen_x, screen_y: event.screen_y, offset_x: event.offset_x, offset_y: event.offset_y,
            delta_x: event.delta_x, delta_y: event.delta_y, pressure: event.pressure,
            tangential_pressure: event.tangential_pressure, tilt_x: event.tilt_x, tilt_y: event.tilt_y,
            twist: event.twist, altitude: event.altitude, azimuth: event.azimuth,
            cancelable: u8::from(event.cancelable), default_prevented: u8::from(event.default_prevented),
            repeat: u8::from(event.repeat), is_composing: u8::from(event.is_composing), is_primary: u8::from(event.is_primary),
        }
    }
}

pub(crate) fn with_document<R>(
    access: &mut DomAccess<'_>,
    callback: impl FnOnce(*mut EngineDocument) -> R,
) -> R {
    let mut document = EngineDocument {
        access: (access as *mut DomAccess<'_>).cast(),
        thread: thread::current().id(),
    };
    callback(&mut document)
}

unsafe fn access<'a>(document: *mut EngineDocument) -> Result<&'a mut DomAccess<'a>, CallError> {
    if document.is_null() {
        return Err(CallError::invalid("document pointer is null"));
    }
    let document = unsafe { &mut *document };
    if document.thread != thread::current().id() {
        return Err(CallError {
            status: DOMLEAF_STATUS_WRONG_THREAD,
            message: "DOM access belongs to the engine thread".to_owned(),
        });
    }
    Ok(unsafe { &mut *document.access.cast::<DomAccess<'a>>() })
}

fn bytes(value: String) -> EngineBytes {
    let value = value.into_bytes().into_boxed_slice();
    EngineBytes { length: value.len(), data: Box::into_raw(value).cast() }
}

fn nodes(value: Vec<u64>) -> EngineNodes {
    let value = value.into_boxed_slice();
    EngineNodes { length: value.len(), data: Box::into_raw(value).cast() }
}

unsafe fn output<T>(
    pointer: *mut T,
    value: impl FnOnce() -> Result<T, String>,
) -> Result<(), CallError> {
    if pointer.is_null() {
        return Err(CallError::invalid("output pointer is null"));
    }
    unsafe { pointer.write(value().map_err(CallError::failure)?) };
    Ok(())
}

/// # Safety
/// `value` must be an array returned by a DOM operation, freed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_nodes_free(value: EngineNodes) {
    if !value.data.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(value.data, value.length)) });
    }
}

/// # Safety
/// The document and node belong to the active callback; input views and output must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_query(
    document: *mut EngineDocument,
    root: u64,
    selector: EngineStringView,
    first_only: u8,
    result: *mut EngineNodes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        let selector = unsafe { read_text(selector) }?;
        unsafe { output(result, || document.query(root, &selector, first_only != 0).map(nodes)) }
    })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_parent(
    document: *mut EngineDocument, node: u64, result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.parent(node)) }
    })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_children(
    document: *mut EngineDocument, node: u64, result: *mut EngineNodes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.children(node).map(nodes)) }
    })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_tag(
    document: *mut EngineDocument, node: u64, result: *mut EngineBytes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.tag(node).map(bytes)) }
    })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_get_text(
    document: *mut EngineDocument, node: u64, result: *mut EngineBytes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.text(node).map(bytes)) }
    })
}

/// # Safety
/// The document and node belong to the active callback; text must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_set_text(
    document: *mut EngineDocument, node: u64, text: EngineStringView,
) -> u32 {
    call(|| unsafe { access(document)?.set_text(node, &read_text(text)?).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback; name and both outputs must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_get_attribute(
    document: *mut EngineDocument,
    node: u64,
    name: EngineStringView,
    result: *mut EngineBytes,
    found: *mut u8,
) -> u32 {
    call(|| {
        if result.is_null() || found.is_null() {
            return Err(CallError::invalid("attribute outputs must not be null"));
        }
        let value = unsafe { access(document)?.attribute(node, &read_text(name)?) }.map_err(CallError::failure)?;
        unsafe {
            found.write(u8::from(value.is_some()));
            result.write(bytes(value.unwrap_or_default()));
        }
        Ok(())
    })
}

/// # Safety
/// The document and node belong to the active callback; both input views must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_set_attribute(
    document: *mut EngineDocument, node: u64, name: EngineStringView, value: EngineStringView,
) -> u32 {
    call(|| unsafe { access(document)?.set_attribute(node, &read_text(name)?, Some(&read_text(value)?)).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback; name must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_remove_attribute(
    document: *mut EngineDocument, node: u64, name: EngineStringView,
) -> u32 {
    call(|| unsafe { access(document)?.set_attribute(node, &read_text(name)?, None).map_err(CallError::failure) })
}

/// # Safety
/// The document belongs to the active callback; name and output must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_create_element(
    document: *mut EngineDocument, name: EngineStringView, result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        let name = unsafe { read_text(name) }?;
        unsafe { output(result, || document.create_element(&name)) }
    })
}

/// # Safety
/// The document belongs to the active callback; text and output must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_create_text(
    document: *mut EngineDocument, text: EngineStringView, result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        let text = unsafe { read_text(text) }?;
        unsafe { output(result, || Ok(document.create_text(&text))) }
    })
}

/// # Safety
/// The document and all node ids belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_insert(
    document: *mut EngineDocument, parent: u64, child: u64, before: u64,
) -> u32 {
    call(|| unsafe { access(document)?.insert(parent, child, before).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_remove(document: *mut EngineDocument, node: u64) -> u32 {
    call(|| unsafe { access(document)?.remove(node).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback; zero clears focus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_focus(document: *mut EngineDocument, node: u64) -> u32 {
    call(|| unsafe { access(document)?.focus(node).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_rect(
    document: *mut EngineDocument, node: u64, result: *mut EngineRect,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.rect(node).map(|rect| EngineRect {
            x: rect.x, y: rect.y, width: rect.width, height: rect.height,
        })) }
    })
}

/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_position(
    document: *mut EngineDocument, node: u64, result: *mut EnginePoint,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.scroll_position(node).map(|point| EnginePoint { x: point.x, y: point.y })) }
    })
}

/// # Safety
/// The document and node belong to the active callback; zero selects the viewport.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_to(
    document: *mut EngineDocument, node: u64, x: f64, y: f64,
) -> u32 {
    call(|| unsafe { access(document)?.scroll_to(node, x, y).map_err(CallError::failure) })
}

/// # Safety
/// The document and node belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_into_view(document: *mut EngineDocument, node: u64) -> u32 {
    call(|| unsafe { access(document)?.scroll_into_view(node).map_err(CallError::failure) })
}
