use std::time::Duration;

use engine_core::{
    ColorScheme, DocumentHandle, DocumentSource, NodeHandle, NodeKind, NodeSnapshot, Point, Rect,
    Viewport,
};

use crate::{
    ENGINE_COLOR_DARK, ENGINE_COLOR_LIGHT, ENGINE_NODE_ANONYMOUS_BLOCK, ENGINE_NODE_COMMENT,
    ENGINE_NODE_DOCUMENT, ENGINE_NODE_ELEMENT, ENGINE_NODE_TEXT, Engine, EngineBytes,
    EngineDocumentSource, EngineHandleArray, EngineNodeAttribute, EngineNodeSnapshot, EnginePoint,
    EngineRect, EngineStringView, EngineViewport, NativeCallError, borrow_engine, free_bytes,
    into_handle_array, into_owned_bytes, leak_slice, read_optional_utf8, read_slice, read_utf8,
    reclaim_slice, require_output, required, run_ffi_call, write_output,
};

pub(crate) fn document(raw: u64) -> Result<DocumentHandle, NativeCallError> {
    required(DocumentHandle::from_raw(raw), "document")
}

pub(crate) fn node(raw: u64) -> Result<NodeHandle, NativeCallError> {
    required(NodeHandle::from_raw(raw), "node")
}

fn into_node_snapshot(snapshot: NodeSnapshot) -> EngineNodeSnapshot {
    let kind = match snapshot.kind {
        NodeKind::Document => ENGINE_NODE_DOCUMENT,
        NodeKind::Element => ENGINE_NODE_ELEMENT,
        NodeKind::AnonymousBlock => ENGINE_NODE_ANONYMOUS_BLOCK,
        NodeKind::Text => ENGINE_NODE_TEXT,
        NodeKind::Comment => ENGINE_NODE_COMMENT,
    };
    let attributes = snapshot
        .attributes
        .into_iter()
        .map(|attribute| EngineNodeAttribute {
            name: into_owned_bytes(attribute.name.into_bytes()),
            value: into_owned_bytes(attribute.value.into_bytes()),
        })
        .collect();
    let (attributes, attributes_length) = leak_slice(attributes);
    EngineNodeSnapshot {
        kind,
        name: into_owned_bytes(snapshot.name.into_bytes()),
        text: into_owned_bytes(snapshot.text.into_bytes()),
        attributes,
        attributes_length,
        children: into_handle_array(
            snapshot
                .children
                .into_iter()
                .map(NodeHandle::to_raw)
                .collect(),
        ),
    }
}

fn into_rect(rect: Rect) -> EngineRect {
    EngineRect {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}

pub(crate) fn convert_viewport(viewport: EngineViewport) -> Result<Viewport, NativeCallError> {
    let color_scheme = match viewport.color_scheme {
        ENGINE_COLOR_LIGHT => ColorScheme::Light,
        ENGINE_COLOR_DARK => ColorScheme::Dark,
        _ => return Err(NativeCallError::invalid("unknown color scheme")),
    };
    Ok(Viewport {
        width: viewport.width,
        height: viewport.height,
        scale_factor: viewport.scale_factor,
        color_scheme,
    })
}

/// # Safety
///
/// Every pointer in `source` must be valid for this call.
unsafe fn convert_document_source(
    source: &EngineDocumentSource,
) -> Result<DocumentSource, NativeCallError> {
    // SAFETY: forwarded from this function's contract.
    let css_views = unsafe {
        read_slice(
            source.author_css,
            source.author_css_length,
            "author stylesheet array",
        )?
    };
    let mut author_css = Vec::with_capacity(css_views.len());
    for css in css_views {
        // SAFETY: forwarded from this function's contract.
        author_css.push(unsafe { read_utf8(*css)? });
    }
    Ok(DocumentSource {
        // SAFETY: forwarded from this function's contract.
        html: unsafe { read_utf8(source.html)? },
        author_css,
        // SAFETY: forwarded from this function's contract.
        base_resource_uri: unsafe { read_optional_utf8(source.base_resource_uri)? },
    })
}

/// # Safety
///
/// All pointers must remain valid for this call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_create(
    engine: *mut Engine,
    source: EngineDocumentSource,
    viewport: EngineViewport,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        // SAFETY: required by this function's contract.
        let source = unsafe { convert_document_source(&source)? };
        let viewport = convert_viewport(viewport)?;
        let handle = engine.core.create_document(source, viewport)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, handle.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_destroy(engine: *mut Engine, document_handle: u64) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.destroy_document(document(document_handle)?)?;
        Ok(())
    })
}

/// # Safety
///
/// All pointers must remain valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_replace_source(
    engine: *mut Engine,
    document_handle: u64,
    source: EngineDocumentSource,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        // SAFETY: required by this function's contract.
        let source = unsafe { convert_document_source(&source)? };
        engine
            .core
            .replace_document_source(document(document_handle)?, source)?;
        Ok(())
    })
}

/// # Safety
///
/// `id` must remain valid for this call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_find_element_by_id(
    engine: *mut Engine,
    document_handle: u64,
    id: EngineStringView,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        // SAFETY: required by this function's contract.
        let id = unsafe { read_utf8(id)? };
        let found = engine
            .core
            .find_element_by_id(document(document_handle)?, &id)?
            .map_or(0, NodeHandle::to_raw);
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, found) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_root(
    engine: *mut Engine,
    document_handle: u64,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let root = engine.core.root_node(document(document_handle)?)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, root.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_snapshot(
    engine: *mut Engine,
    document_handle: u64,
    node_handle: u64,
    output: *mut EngineNodeSnapshot,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let snapshot = engine
            .core
            .snapshot_node(document(document_handle)?, node(node_handle)?)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, into_node_snapshot(snapshot)) };
        Ok(())
    })
}

/// # Safety
///
/// `snapshot` must be empty or have been returned by `engine_node_snapshot` and not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_snapshot_free(snapshot: EngineNodeSnapshot) {
    // SAFETY: every pointer in the snapshot comes from `into_node_snapshot` by this contract.
    unsafe {
        free_bytes(snapshot.name);
        free_bytes(snapshot.text);
        if let Some(attributes) = reclaim_slice(snapshot.attributes, snapshot.attributes_length) {
            for attribute in attributes.iter() {
                free_bytes(attribute.name);
                free_bytes(attribute.value);
            }
        }
        drop(reclaim_slice(
            snapshot.children.data,
            snapshot.children.length,
        ));
    }
}

/// # Safety
///
/// `name` must remain valid for this call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_create_element(
    engine: *mut Engine,
    document_handle: u64,
    name: EngineStringView,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        // SAFETY: required by this function's contract.
        let name = unsafe { read_utf8(name)? };
        let created = engine
            .core
            .create_element(document(document_handle)?, &name)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, created.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `text` must remain valid for this call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_create_text(
    engine: *mut Engine,
    document_handle: u64,
    text: EngineStringView,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        // SAFETY: required by this function's contract.
        let text = unsafe { read_utf8(text)? };
        let created = engine.core.create_text(document(document_handle)?, &text)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, created.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_append(
    engine: *mut Engine,
    document_handle: u64,
    parent: u64,
    child: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine
            .core
            .append_node(document(document_handle)?, node(parent)?, node(child)?)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_insert_before(
    engine: *mut Engine,
    document_handle: u64,
    anchor: u64,
    inserted: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.insert_node_before(
            document(document_handle)?,
            node(anchor)?,
            node(inserted)?,
        )?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_move(
    engine: *mut Engine,
    document_handle: u64,
    moved: u64,
    new_parent: u64,
    before: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.move_node(
            document(document_handle)?,
            node(moved)?,
            node(new_parent)?,
            NodeHandle::from_raw(before),
        )?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_remove(
    engine: *mut Engine,
    document_handle: u64,
    removed: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine
            .core
            .remove_node(document(document_handle)?, node(removed)?)?;
        Ok(())
    })
}

/// # Safety
///
/// String pointers must remain valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_set_attribute(
    engine: *mut Engine,
    document_handle: u64,
    target: u64,
    name: EngineStringView,
    value: EngineStringView,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        // SAFETY: required by this function's contract.
        let (name, value) = unsafe { (read_utf8(name)?, read_utf8(value)?) };
        engine
            .core
            .set_attribute(document(document_handle)?, node(target)?, &name, &value)?;
        Ok(())
    })
}

/// # Safety
///
/// `name` must remain valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_remove_attribute(
    engine: *mut Engine,
    document_handle: u64,
    target: u64,
    name: EngineStringView,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        // SAFETY: required by this function's contract.
        let name = unsafe { read_utf8(name)? };
        engine
            .core
            .remove_attribute(document(document_handle)?, node(target)?, &name)?;
        Ok(())
    })
}

/// # Safety
///
/// `text` must remain valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_replace_text(
    engine: *mut Engine,
    document_handle: u64,
    target: u64,
    text: EngineStringView,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        // SAFETY: required by this function's contract.
        let text = unsafe { read_utf8(text)? };
        engine
            .core
            .replace_text_content(document(document_handle)?, node(target)?, &text)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_set_viewport(
    engine: *mut Engine,
    document_handle: u64,
    viewport: EngineViewport,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        let viewport = convert_viewport(viewport)?;
        engine
            .core
            .set_viewport(document(document_handle)?, viewport)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_resolve(
    engine: *mut Engine,
    document_handle: u64,
    animation_time_nanoseconds: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        crate::model::apply_signals(&mut engine)?;
        engine.core.resolve(
            document(document_handle)?,
            Duration::from_nanos(animation_time_nanoseconds),
        )?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_is_animating(
    engine: *mut Engine,
    document_handle: u64,
    output: *mut u8,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let animating = engine.core.is_animating(document(document_handle)?)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, u8::from(animating)) };
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one rectangle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_border_box(
    engine: *mut Engine,
    document_handle: u64,
    target: u64,
    output: *mut EngineRect,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let rect = engine
            .core
            .border_box(document(document_handle)?, node(target)?)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, into_rect(rect)) };
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one rectangle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_node_scrollport(
    engine: *mut Engine,
    document_handle: u64,
    target: u64,
    output: *mut EngineRect,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let rect = engine
            .core
            .scrollport(document(document_handle)?, node(target)?)?;
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, into_rect(rect)) };
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one handle array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_hit_test(
    engine: *mut Engine,
    document_handle: u64,
    point: EnginePoint,
    output: *mut EngineHandleArray,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by this function's contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let nodes = engine
            .core
            .hit_test(document(document_handle)?, Point::new(point.x, point.y))?;
        let handles = into_handle_array(nodes.into_iter().map(NodeHandle::to_raw).collect());
        // SAFETY: checked above; writable by this function's contract.
        unsafe { write_output(output, handles) };
        Ok(())
    })
}

/// `cursor` value of [`EngineShellRequests`] when the document did not change the cursor.
pub const ENGINE_CURSOR_UNCHANGED: u32 = u32::MAX;
/// `ime_enabled` value of [`EngineShellRequests`] when the document did not change it.
pub const ENGINE_IME_UNCHANGED: u8 = 2;

/// Requests of a document to its host; owned strings are freed with
/// `engine_shell_requests_free`.
#[repr(C)]
pub struct EngineShellRequests {
    pub redraw: u8,
    /// A CSS cursor keyword index in the order of the `Cursor` enumeration, or
    /// `ENGINE_CURSOR_UNCHANGED`.
    pub cursor: u32,
    /// 0 or 1, or `ENGINE_IME_UNCHANGED`.
    pub ime_enabled: u8,
    pub has_ime_area: u8,
    pub ime_area: EngineRect,
    pub has_clipboard_text: u8,
    pub clipboard_text: EngineBytes,
    pub clipboard_requested: u8,
    pub has_title: u8,
    pub title: EngineBytes,
}

/// Takes the cursor, clipboard, input method, title and redraw requests of a document, for
/// applications that present documents in their own windows.
///
/// # Safety
///
/// `output` must point to writable storage for one `EngineShellRequests`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_document_take_shell_requests(
    engine: *mut Engine,
    document_handle: u64,
    output: *mut EngineShellRequests,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let requests = engine
            .core
            .take_shell_requests(document(document_handle)?)?;
        let empty = || into_owned_bytes(Vec::new());
        let result = EngineShellRequests {
            redraw: u8::from(requests.redraw),
            cursor: requests
                .cursor
                .map_or(ENGINE_CURSOR_UNCHANGED, |cursor| cursor as u32),
            ime_enabled: requests.ime_enabled.map_or(ENGINE_IME_UNCHANGED, u8::from),
            has_ime_area: u8::from(requests.ime_area.is_some()),
            ime_area: requests.ime_area.map_or(
                EngineRect {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                },
                into_rect,
            ),
            has_clipboard_text: u8::from(requests.clipboard_text.is_some()),
            clipboard_text: requests
                .clipboard_text
                .map_or_else(empty, |text| into_owned_bytes(text.into_bytes())),
            clipboard_requested: u8::from(requests.clipboard_requested),
            has_title: u8::from(requests.title.is_some()),
            title: requests
                .title
                .map_or_else(empty, |title| into_owned_bytes(title.into_bytes())),
        };
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, result) };
        Ok(())
    })
}

/// # Safety
///
/// `requests` must be zeroed or come from `engine_document_take_shell_requests` and must not be
/// freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_shell_requests_free(requests: EngineShellRequests) {
    // SAFETY: the strings come from `engine_document_take_shell_requests` by the contract.
    unsafe {
        free_bytes(requests.clipboard_text);
        free_bytes(requests.title);
    }
}
