use std::ffi::c_void;
use std::thread::{self, ThreadId};

use domleaf_core::{DomAccess, Event};

use crate::{
    CallError, DOMLEAF_STATUS_WRONG_THREAD, EngineBytes, EngineStringView, call, owned_bytes,
    read_text, string_view,
};

/// DOM access borrowed for a single callback on the engine thread.
pub struct EngineDocument {
    access: *mut c_void,
    thread: ThreadId,
}

/// An owned array of node identifiers. Return it to the library with domleaf_nodes_free.
#[repr(C)]
pub struct EngineNodes {
    /// Start of the buffer, or null for an empty view.
    pub data: *mut u64,

    /// Number of node identifiers.
    pub length: usize,
}

/// Two coordinates in CSS pixels.
#[repr(C)]
pub struct EnginePoint {
    /// Horizontal coordinate in CSS pixels.
    pub x: f64,

    /// Vertical coordinate in CSS pixels.
    pub y: f64,
}

/// Position and extent in CSS pixels.
#[repr(C)]
pub struct EngineRect {
    /// Horizontal coordinate in CSS pixels.
    pub x: f64,

    /// Vertical coordinate in CSS pixels.
    pub y: f64,

    /// Width in CSS pixels.
    pub width: f64,

    /// Height in CSS pixels.
    pub height: f64,
}

/// Event snapshot borrowed for the host callback. Only default prevention can be written back.
#[repr(C)]
pub struct EngineEvent {
    /// DOM event name.
    pub event_type: EngineStringView,

    /// Logical key value.
    pub key: EngineStringView,

    /// Physical key code.
    pub code: EngineStringView,

    /// Text supplied by the input event.
    pub text: EngineStringView,

    /// Reported control value.
    pub value: EngineStringView,

    /// Original target node identifier.
    pub target: u64,

    /// Identifier of the node handling this event.
    pub current_target: u64,

    /// Identifier of the pointer that produced the event.
    pub pointer_id: u64,

    /// Modifier and lock states at dispatch.
    pub modifiers: u32,

    /// Keyboard location, distinguishing left, right and keypad keys where available.
    pub location: u32,

    /// Device category reported for a pointer event.
    pub pointer_type: u32,

    /// Bit mask of pressed pointer buttons.
    pub buttons: u32,

    /// Units used for wheel deltas.
    pub delta_mode: u32,

    /// Button associated with this event.
    pub button: i32,

    /// Horizontal coordinate in CSS pixels relative to the viewport.
    pub client_x: f64,

    /// Vertical coordinate in CSS pixels relative to the viewport.
    pub client_y: f64,

    /// Horizontal coordinate in CSS pixels relative to the document.
    pub page_x: f64,

    /// Vertical coordinate in CSS pixels relative to the document.
    pub page_y: f64,

    /// Horizontal coordinate in CSS pixels relative to the screen.
    pub screen_x: f64,

    /// Vertical coordinate in CSS pixels relative to the screen.
    pub screen_y: f64,

    /// Horizontal coordinate in CSS pixels relative to the target.
    pub offset_x: f64,

    /// Vertical coordinate in CSS pixels relative to the target.
    pub offset_y: f64,

    /// Horizontal wheel movement in the units given by DeltaMode.
    pub delta_x: f64,

    /// Vertical wheel movement in the units given by DeltaMode.
    pub delta_y: f64,

    /// Normalized pointer pressure.
    pub pressure: f64,

    /// Normalized tangential pointer pressure.
    pub tangential_pressure: f64,

    /// Pen tilt about the horizontal axis in degrees.
    pub tilt_x: f64,

    /// Pen tilt about the vertical axis in degrees.
    pub tilt_y: f64,

    /// Rotation about the pen axis in degrees.
    pub twist: f64,

    /// Pen altitude angle in radians.
    pub altitude: f64,

    /// Pen azimuth angle in radians.
    pub azimuth: f64,

    /// Whether a handler can suppress the default action.
    pub cancelable: u8,

    /// Whether the default action has been suppressed.
    pub default_prevented: u8,

    /// Whether this key event is a repeat.
    pub repeat: u8,

    /// Whether the event occurred during text composition.
    pub is_composing: u8,

    /// Whether this is the primary pointer for its device type.
    pub is_primary: u8,
}

impl EngineEvent {
    pub(crate) fn new(event: &Event) -> Self {
        Self {
            event_type: string_view(event.name),
            key: string_view(&event.key),
            code: string_view(&event.code),
            text: string_view(&event.text),
            value: string_view(&event.value),
            target: event.target,
            current_target: event.current_target,
            pointer_id: event.pointer_id,
            modifiers: event.modifiers,
            location: event.location,
            pointer_type: event.pointer_type,
            buttons: event.buttons,
            delta_mode: event.delta_mode,
            button: event.button,
            client_x: event.client_x,
            client_y: event.client_y,
            page_x: event.page_x,
            page_y: event.page_y,
            screen_x: event.screen_x,
            screen_y: event.screen_y,
            offset_x: event.offset_x,
            offset_y: event.offset_y,
            delta_x: event.delta_x,
            delta_y: event.delta_y,
            pressure: event.pressure,
            tangential_pressure: event.tangential_pressure,
            tilt_x: event.tilt_x,
            tilt_y: event.tilt_y,
            twist: event.twist,
            altitude: event.altitude,
            azimuth: event.azimuth,
            cancelable: u8::from(event.cancelable),
            default_prevented: u8::from(event.default_prevented),
            repeat: u8::from(event.repeat),
            is_composing: u8::from(event.is_composing),
            is_primary: u8::from(event.is_primary),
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
            native_code: None,
            status: DOMLEAF_STATUS_WRONG_THREAD,
            message: "DOM access belongs to the engine thread".to_owned(),
        });
    }
    Ok(unsafe { &mut *document.access.cast::<DomAccess<'a>>() })
}

fn nodes(value: Vec<u64>) -> EngineNodes {
    let value = value.into_boxed_slice();
    EngineNodes {
        length: value.len(),
        data: Box::into_raw(value).cast(),
    }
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

/// Releases an owned array of node identifiers.
///
/// # Safety
/// `value` must be an array returned by a DOM operation, freed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_nodes_free(value: EngineNodes) {
    if !value.data.is_null() {
        drop(unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(value.data, value.length))
        });
    }
}

/// Finds nodes matching a CSS selector.
///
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
        unsafe {
            output(result, || {
                document.query(root, &selector, first_only != 0).map(nodes)
            })
        }
    })
}

/// Looks up the node's parent.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_parent(
    document: *mut EngineDocument,
    node: u64,
    result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.parent(node)) }
    })
}

/// Collects the node's direct children in document order.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_children(
    document: *mut EngineDocument,
    node: u64,
    result: *mut EngineNodes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.children(node).map(nodes)) }
    })
}

/// Reads the element tag name.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_tag(
    document: *mut EngineDocument,
    node: u64,
    result: *mut EngineBytes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.tag(node).map(owned_bytes)) }
    })
}

/// Reads the node's text content.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_get_text(
    document: *mut EngineDocument,
    node: u64,
    result: *mut EngineBytes,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe { output(result, || document.text(node).map(owned_bytes)) }
    })
}

/// Replaces the node's text content.
///
/// # Safety
/// The document and node belong to the active callback; text must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_set_text(
    document: *mut EngineDocument,
    node: u64,
    text: EngineStringView,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .set_text(node, &read_text(text)?)
            .map_err(CallError::failure)
    })
}

/// Looks up an element attribute, distinguishing an absent attribute from an empty value.
///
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
        let value = unsafe { access(document)?.attribute(node, &read_text(name)?) }
            .map_err(CallError::failure)?;
        unsafe {
            found.write(u8::from(value.is_some()));
            result.write(owned_bytes(value.unwrap_or_default()));
        }
        Ok(())
    })
}

/// Sets or replaces an element attribute.
///
/// # Safety
/// The document and node belong to the active callback; both input views must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_set_attribute(
    document: *mut EngineDocument,
    node: u64,
    name: EngineStringView,
    value: EngineStringView,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .set_attribute(node, &read_text(name)?, Some(&read_text(value)?))
            .map_err(CallError::failure)
    })
}

/// Removes an element attribute if present.
///
/// # Safety
/// The document and node belong to the active callback; name must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_remove_attribute(
    document: *mut EngineDocument,
    node: u64,
    name: EngineStringView,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .set_attribute(node, &read_text(name)?, None)
            .map_err(CallError::failure)
    })
}

/// Creates a detached element for insertion during the current callback.
///
/// # Safety
/// The document belongs to the active callback; name and output must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_create_element(
    document: *mut EngineDocument,
    name: EngineStringView,
    result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        let name = unsafe { read_text(name) }?;
        unsafe { output(result, || document.create_element(&name)) }
    })
}

/// Creates a detached text node for insertion during the current callback.
///
/// # Safety
/// The document belongs to the active callback; text and output must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_create_text(
    document: *mut EngineDocument,
    text: EngineStringView,
    result: *mut u64,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        let text = unsafe { read_text(text) }?;
        unsafe { output(result, || Ok(document.create_text(&text))) }
    })
}

/// Inserts a node before a child or appends it.
///
/// # Safety
/// The document and all node ids belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_insert(
    document: *mut EngineDocument,
    parent: u64,
    child: u64,
    before: u64,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .insert(parent, child, before)
            .map_err(CallError::failure)
    })
}

/// Removes the node and its subtree.
///
/// # Safety
/// The document and node belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_remove(document: *mut EngineDocument, node: u64) -> u32 {
    call(|| unsafe { access(document)?.remove(node).map_err(CallError::failure) })
}

/// Moves or clears keyboard focus.
///
/// # Safety
/// The document and node belong to the active callback; zero clears focus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_focus(document: *mut EngineDocument, node: u64) -> u32 {
    call(|| unsafe { access(document)?.focus(node).map_err(CallError::failure) })
}

/// Reads the node's bounds from the most recent layout.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_rect(
    document: *mut EngineDocument,
    node: u64,
    result: *mut EngineRect,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe {
            output(result, || {
                document.rect(node).map(|rect| EngineRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                })
            })
        }
    })
}

/// Reads the current scroll offset.
///
/// # Safety
/// The document and node belong to the active callback; output must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_position(
    document: *mut EngineDocument,
    node: u64,
    result: *mut EnginePoint,
) -> u32 {
    call(|| {
        let document = unsafe { access(document) }?;
        unsafe {
            output(result, || {
                document.scroll_position(node).map(|point| EnginePoint {
                    x: point.x,
                    y: point.y,
                })
            })
        }
    })
}

/// Sets a scroll offset in CSS pixels.
///
/// # Safety
/// The document and node belong to the active callback; zero selects the viewport.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_to(
    document: *mut EngineDocument,
    node: u64,
    x: f64,
    y: f64,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .scroll_to(node, x, y)
            .map_err(CallError::failure)
    })
}

/// Scrolls the containing view to show the node.
///
/// # Safety
/// The document and node belong to the active callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dom_scroll_into_view(
    document: *mut EngineDocument,
    node: u64,
) -> u32 {
    call(|| unsafe {
        access(document)?
            .scroll_into_view(node)
            .map_err(CallError::failure)
    })
}
