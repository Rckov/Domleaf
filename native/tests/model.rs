use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;

use engine_native::*;

/// The application side of the test: one root object with a `Name` property.
struct Model {
    engine: Cell<*mut Engine>,
    name: RefCell<String>,
    references: Cell<i64>,
    reentrant_status: Cell<u32>,
}

fn view(text: &str) -> EngineStringView {
    EngineStringView {
        data: text.as_ptr(),
        length: text.len(),
    }
}

fn empty() -> EngineStringView {
    EngineStringView {
        data: ptr::null(),
        length: 0,
    }
}

/// # Safety
///
/// `user_data` is the test model.
unsafe fn model<'a>(user_data: *mut c_void) -> &'a Model {
    // SAFETY: the test passes a live model as user data.
    unsafe { &*user_data.cast::<Model>() }
}

unsafe extern "C" fn get_property(
    user_data: *mut c_void,
    _object: u64,
    name: EngineStringView,
    result: *mut EngineValue,
) -> u8 {
    // SAFETY: test callback contract.
    let model = unsafe { model(user_data) };
    let mut root = 0;
    // The engine is busy inside this callback, so this call must be refused.
    // SAFETY: the engine pointer is live and the output is writable.
    model
        .reentrant_status
        .set(unsafe { engine_document_root(model.engine.get(), 1, &mut root) });
    // SAFETY: the name view is valid for the callback.
    let name = unsafe { std::slice::from_raw_parts(name.data, name.length) };
    if name != b"Name" {
        return 0;
    }
    let text = model.name.borrow();
    // SAFETY: the engine passes a writable result; the text lives in the model.
    unsafe {
        *result = EngineValue {
            kind: ENGINE_VALUE_TEXT,
            boolean: 0,
            integer: 0,
            number: 0.0,
            text: view(&text),
            object: 0,
        };
    }
    1
}

unsafe extern "C" fn unused_set(
    _: *mut c_void,
    _: u64,
    _: EngineStringView,
    _: *const EngineValue,
) -> u8 {
    0
}
unsafe extern "C" fn unused_can(_: *mut c_void, _: u64, _: *const EngineValue, _: *mut u8) -> u8 {
    0
}
unsafe extern "C" fn unused_execute(_: *mut c_void, _: u64, _: *const EngineValue) -> u8 {
    0
}
unsafe extern "C" fn unused_convert(
    _: *mut c_void,
    _: EngineStringView,
    _: *const EngineValue,
    _: *mut EngineValue,
) -> u8 {
    0
}
unsafe extern "C" fn unused_length(_: *mut c_void, _: u64, _: *mut i64) -> u8 {
    0
}
unsafe extern "C" fn unused_item(_: *mut c_void, _: u64, _: u64, _: *mut EngineValue) -> u8 {
    0
}
unsafe extern "C" fn unused_display(_: *mut c_void, _: u64, _: *mut EngineStringView) -> u8 {
    0
}
unsafe extern "C" fn unused_equals(_: *mut c_void, _: u64, _: u64, _: *mut u8) -> u8 {
    0
}
unsafe extern "C" fn unused_component(
    _: *mut c_void,
    _: EngineStringView,
    _: *const EngineAttribute,
    _: usize,
    _: *mut EngineValue,
) -> u8 {
    0
}
unsafe extern "C" fn retain(user_data: *mut c_void, _: u64) {
    // SAFETY: test callback contract.
    let model = unsafe { model(user_data) };
    model.references.set(model.references.get() + 1);
}
unsafe extern "C" fn release(user_data: *mut c_void, _: u64) {
    // SAFETY: test callback contract.
    let model = unsafe { model(user_data) };
    model.references.set(model.references.get() - 1);
}
unsafe extern "C" fn error_message(_: *mut c_void, message: *mut EngineStringView) {
    // SAFETY: the engine passes a writable view; the text is static.
    unsafe { *message = view("unknown property") };
}

fn text_of(engine: *mut Engine, document: u64, id: &str) -> String {
    let mut node = 0;
    // SAFETY: valid engine and outputs.
    unsafe {
        assert_eq!(
            engine_document_find_element_by_id(engine, document, view(id), &mut node),
            ENGINE_STATUS_OK
        );
        let mut snapshot = std::mem::MaybeUninit::<EngineNodeSnapshot>::uninit();
        assert_eq!(
            engine_node_snapshot(engine, document, node, snapshot.as_mut_ptr()),
            ENGINE_STATUS_OK
        );
        let snapshot = snapshot.assume_init();
        let child = *snapshot.children.data;
        engine_node_snapshot_free(snapshot);
        let mut text = std::mem::MaybeUninit::<EngineNodeSnapshot>::uninit();
        assert_eq!(
            engine_node_snapshot(engine, document, child, text.as_mut_ptr()),
            ENGINE_STATUS_OK
        );
        let text = text.assume_init();
        let result =
            String::from_utf8_lossy(std::slice::from_raw_parts(text.text.data, text.text.length))
                .into_owned();
        engine_node_snapshot_free(text);
        result
    }
}

#[test]
fn callbacks_bind_refuse_reentry_and_apply_changes_from_other_threads() {
    let model = Model {
        engine: Cell::new(ptr::null_mut()),
        name: RefCell::new("first".to_owned()),
        references: Cell::new(1),
        reentrant_status: Cell::new(ENGINE_STATUS_OK),
    };
    let options = EngineOptions {
        size: size_of::<EngineOptions>() as u32,
        power_preference: ENGINE_POWER_HIGH,
    };
    let mut engine = ptr::null_mut();
    // SAFETY: valid options and output.
    assert_eq!(
        unsafe { engine_new(&options, &mut engine) },
        ENGINE_STATUS_OK
    );
    model.engine.set(engine);
    let callbacks = EngineHostCallbacks {
        size: size_of::<EngineHostCallbacks>() as u32,
        user_data: ptr::from_ref(&model).cast_mut().cast(),
        get_property: Some(get_property),
        set_property: Some(unused_set),
        can_execute: Some(unused_can),
        execute: Some(unused_execute),
        convert: Some(unused_convert),
        list_length: Some(unused_length),
        list_item: Some(unused_item),
        display: Some(unused_display),
        equals: Some(unused_equals),
        create_component: Some(unused_component),
        retain: Some(retain),
        release: Some(release),
        error_message: Some(error_message),
        load_resource: None,
        dispatch_posted: None,
        window_closed: None,
        diagnostics_available: None,
    };
    // SAFETY: the callbacks and model outlive the engine.
    assert_eq!(
        unsafe { engine_set_host_callbacks(engine, &callbacks) },
        ENGINE_STATUS_OK
    );

    let source = EngineDocumentSource {
        html: view("<p id='p'>{Name}</p>"),
        author_css: ptr::null(),
        author_css_length: 0,
        base_resource_uri: empty(),
    };
    let viewport = EngineViewport {
        width: 100.0,
        height: 100.0,
        scale_factor: 1.0,
        color_scheme: ENGINE_COLOR_LIGHT,
    };
    let mut document = 0;
    // SAFETY: valid engine and arguments.
    unsafe {
        assert_eq!(
            engine_document_create(engine, source, viewport, &mut document),
            ENGINE_STATUS_OK
        );
        assert_eq!(engine_document_bind(engine, document, 7), ENGINE_STATUS_OK);
        assert_eq!(
            engine_document_resolve(engine, document, 0),
            ENGINE_STATUS_OK
        );
    }
    assert_eq!(model.reentrant_status.get(), ENGINE_STATUS_REENTRANT);
    assert_eq!(text_of(engine, document, "p"), "first");

    *model.name.borrow_mut() = "second".to_owned();
    let address = engine as usize;
    std::thread::spawn(move || {
        // SAFETY: the engine outlives the thread and this function is thread-safe.
        unsafe { engine_model_changed(address as *mut Engine, 7, view("Name")) }
    })
    .join()
    .map(|status| assert_eq!(status, ENGINE_STATUS_OK))
    .unwrap();
    // SAFETY: valid engine and document.
    assert_eq!(
        unsafe { engine_document_resolve(engine, document, 0) },
        ENGINE_STATUS_OK
    );
    assert_eq!(text_of(engine, document, "p"), "second");

    // SAFETY: valid engine and handles.
    unsafe {
        assert_eq!(engine_document_destroy(engine, document), ENGINE_STATUS_OK);
        assert_eq!(engine_free(engine), ENGINE_STATUS_OK);
    }
    assert_eq!(model.references.get(), 0);
}
