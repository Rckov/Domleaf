use std::ptr;

use engine_native::*;

fn view(text: &str) -> EngineStringView {
    EngineStringView {
        data: text.as_ptr(),
        length: text.len(),
    }
}

fn new_engine() -> *mut Engine {
    let options = EngineOptions {
        size: size_of::<EngineOptions>() as u32,
        power_preference: ENGINE_POWER_HIGH,
    };
    let mut engine = ptr::null_mut();
    // SAFETY: valid options and output storage.
    assert_eq!(
        unsafe { engine_new(&options, &mut engine) },
        ENGINE_STATUS_OK
    );
    engine
}

fn create_document(engine: *mut Engine, html: &str) -> u64 {
    let source = EngineDocumentSource {
        html: view(html),
        author_css: ptr::null(),
        author_css_length: 0,
        base_resource_uri: EngineStringView {
            data: ptr::null(),
            length: 0,
        },
    };
    let viewport = EngineViewport {
        width: 200.0,
        height: 100.0,
        scale_factor: 1.0,
        color_scheme: ENGINE_COLOR_LIGHT,
    };
    let mut document = 0;
    // SAFETY: the engine is live and every pointer is valid for the call.
    let status = unsafe { engine_document_create(engine, source, viewport, &mut document) };
    assert_eq!(status, ENGINE_STATUS_OK);
    document
}

fn last_error() -> String {
    let message = engine_last_error_message();
    // SAFETY: the bytes come from the library and are freed once below.
    unsafe {
        let text = if message.data.is_null() {
            String::new()
        } else {
            String::from_utf8_lossy(std::slice::from_raw_parts(message.data, message.length))
                .into_owned()
        };
        engine_bytes_free(message);
        text
    }
}

#[test]
fn options_from_an_older_shorter_structure_use_defaults() {
    // A caller compiled against a structure that only had the size field.
    let size_only: u32 = size_of::<u32>() as u32;
    let mut engine = ptr::null_mut();
    // SAFETY: the pointer covers the declared four bytes.
    let status = unsafe { engine_new(ptr::from_ref(&size_only).cast(), &mut engine) };
    assert_eq!(status, ENGINE_STATUS_OK);
    // SAFETY: the engine was created on this thread.
    assert_eq!(unsafe { engine_free(engine) }, ENGINE_STATUS_OK);

    let mut engine = ptr::null_mut();
    // SAFETY: a null options pointer is rejected before it is read.
    let status = unsafe { engine_new(ptr::null(), &mut engine) };
    assert_eq!(status, ENGINE_STATUS_INVALID_ARGUMENT);
    assert!(engine.is_null());
}

#[test]
fn calls_from_another_thread_are_rejected_and_leave_the_engine_usable() {
    let engine = new_engine();
    let address = engine as usize;
    let status = std::thread::spawn(move || {
        let mut document = 0;
        let source = EngineDocumentSource {
            html: view("<p></p>"),
            author_css: ptr::null(),
            author_css_length: 0,
            base_resource_uri: EngineStringView {
                data: ptr::null(),
                length: 0,
            },
        };
        let viewport = EngineViewport {
            width: 10.0,
            height: 10.0,
            scale_factor: 1.0,
            color_scheme: ENGINE_COLOR_LIGHT,
        };
        // SAFETY: the engine stays alive; the call must be rejected as a wrong-thread call.
        let create = unsafe {
            engine_document_create(address as *mut Engine, source, viewport, &mut document)
        };
        // SAFETY: as above.
        let free = unsafe { engine_free(address as *mut Engine) };
        (create, free, document)
    })
    .join()
    .unwrap();
    assert_eq!(
        status,
        (ENGINE_STATUS_WRONG_THREAD, ENGINE_STATUS_WRONG_THREAD, 0)
    );
    create_document(engine, "<p></p>");
    // SAFETY: the engine was created on this thread.
    assert_eq!(unsafe { engine_free(engine) }, ENGINE_STATUS_OK);
}

#[test]
fn handles_are_checked_and_snapshots_are_released_as_one_allocation() {
    let engine = new_engine();
    let document = create_document(engine, "<div id='a' class='x'>text</div>");
    let mut node = 0;
    // SAFETY: valid engine, string view and output.
    let status =
        unsafe { engine_document_find_element_by_id(engine, document, view("a"), &mut node) };
    assert_eq!(status, ENGINE_STATUS_OK);
    assert_ne!(node, 0);

    let mut snapshot = std::mem::MaybeUninit::<EngineNodeSnapshot>::uninit();
    // SAFETY: valid engine and output.
    let status = unsafe { engine_node_snapshot(engine, document, node, snapshot.as_mut_ptr()) };
    assert_eq!(status, ENGINE_STATUS_OK);
    // SAFETY: written by the successful call above.
    let snapshot = unsafe { snapshot.assume_init() };
    assert_eq!(snapshot.kind, ENGINE_NODE_ELEMENT);
    assert_eq!(snapshot.attributes_length, 2);
    assert_eq!(snapshot.children.length, 1);
    // SAFETY: the snapshot comes from the library and is freed once.
    unsafe { engine_node_snapshot_free(snapshot) };

    // SAFETY: valid engine; the zero handle must be rejected.
    let status = unsafe { engine_node_remove(engine, document, 0) };
    assert_eq!(status, ENGINE_STATUS_INVALID_HANDLE);
    assert!(last_error().contains("node"));

    // SAFETY: valid engine and handles.
    assert_eq!(
        unsafe { engine_node_remove(engine, document, node) },
        ENGINE_STATUS_OK
    );
    // SAFETY: valid engine; the removed node must be reported as destroyed.
    let status = unsafe { engine_node_remove(engine, document, node) };
    assert_eq!(status, ENGINE_STATUS_DESTROYED_HANDLE);

    // SAFETY: valid engine; a document handle used as a node handle is invalid.
    let status = unsafe { engine_node_remove(engine, document, document) };
    assert_eq!(status, ENGINE_STATUS_INVALID_HANDLE);

    // SAFETY: valid engine and handle.
    assert_eq!(
        unsafe { engine_document_destroy(engine, document) },
        ENGINE_STATUS_OK
    );
    let mut root = 0;
    // SAFETY: valid engine; the destroyed document must be rejected.
    let status = unsafe { engine_document_root(engine, document, &mut root) };
    assert_eq!(status, ENGINE_STATUS_DESTROYED_HANDLE);
    assert_eq!(root, 0);
    // SAFETY: the engine was created on this thread.
    assert_eq!(unsafe { engine_free(engine) }, ENGINE_STATUS_OK);
}

#[test]
fn null_outputs_and_invalid_strings_fail_without_writing() {
    let engine = new_engine();
    let document = create_document(engine, "<p></p>");
    // SAFETY: valid engine; the null output must be rejected.
    let status =
        unsafe { engine_node_create_element(engine, document, view("div"), ptr::null_mut()) };
    assert_eq!(status, ENGINE_STATUS_INVALID_ARGUMENT);

    let invalid = [0xff_u8, 0xfe];
    let mut node = 7;
    let name = EngineStringView {
        data: invalid.as_ptr(),
        length: invalid.len(),
    };
    // SAFETY: valid engine and output; the string is not UTF-8.
    let status = unsafe { engine_node_create_element(engine, document, name, &mut node) };
    assert_eq!(status, ENGINE_STATUS_INVALID_ARGUMENT);
    assert_eq!(node, 7);
    // SAFETY: the engine was created on this thread.
    assert_eq!(unsafe { engine_free(engine) }, ENGINE_STATUS_OK);
}
