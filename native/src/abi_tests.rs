use crate::{
    EngineAttribute, EngineBytes, EngineEvent, EngineHostCallbacks, EngineNodes, EnginePoint,
    EngineRect, EngineStringView, EngineValue, EngineWindowOptions,
};
use std::mem::{align_of, offset_of, size_of};

#[test]
fn windows_x64_c_layout() {
    macro_rules! layout {
        ($type:ty, $size:expr, $alignment:expr, $($field:ident = $offset:expr,)+) => {
            assert_eq!(size_of::<$type>(), $size, stringify!($type));
            assert_eq!(align_of::<$type>(), $alignment, stringify!($type));
            $(assert_eq!(offset_of!($type, $field), $offset, stringify!($field));)+
        };
    }

    use crate::runtime::operation::{Capabilities, Completion, OperationResult};
    layout!(
        crate::picker::Filter,
        48,
        8,
        name = 0,
        extensions = 16,
        extension_count = 24,
        mime_types = 32,
        mime_count = 40,
    );
    layout!(
        crate::picker::PickerOptions,
        80,
        8,
        kind = 0,
        multiple = 4,
        overwrite = 5,
        title = 8,
        filename = 24,
        extension = 40,
        folder = 56,
        filters = 64,
        filter_count = 72,
    );
    layout!(crate::picker::Items, 16, 8, data = 0, length = 8,);
    layout!(
        crate::storage::ItemInfo,
        56,
        8,
        name = 0,
        uri = 16,
        local_path = 32,
        kind = 48,
    );
    layout!(
        crate::EngineMessageOptions,
        40,
        8,
        title = 0,
        text = 16,
        buttons = 32,
        default_button = 36,
    );
    layout!(
        crate::NativeDiagnostic,
        120,
        8,
        code = 0,
        severity = 4,
        message = 8,
        resource_uri = 24,
        component_uri = 40,
        binding_expression = 56,
        property_path = 72,
        window_id = 88,
        operation_id = 96,
        native_error_code = 104,
        has_native_error = 112,
    );
    layout!(Completion, 24, 8, context = 0, complete = 8, release = 16,);
    layout!(
        OperationResult,
        56,
        8,
        outcome = 0,
        reason = 4,
        error = 8,
        message = 16,
        value = 32,
        native_error = 40,
        has_native_error = 48,
    );
    layout!(crate::preferences::Snapshot, 8, 4, theme = 0, motion = 4,);
    layout!(
        Capabilities,
        16,
        8,
        available = 0,
        can_disable_overwrite_confirmation = 8,
    );
    layout!(EngineBytes, 16, 8, data = 0, length = 8,);
    layout!(EngineStringView, 16, 8, data = 0, length = 8,);
    layout!(
        EngineValue,
        48,
        8,
        kind = 0,
        boolean = 4,
        integer = 8,
        number = 16,
        text = 24,
        object = 40,
    );
    layout!(EngineAttribute, 32, 8, name = 0, value = 16,);
    layout!(EngineNodes, 16, 8, data = 0, length = 8,);
    layout!(EnginePoint, 16, 8, x = 0, y = 8,);
    layout!(EngineRect, 32, 8, x = 0, y = 8, width = 16, height = 24,);
    layout!(
        EngineWindowOptions,
        80,
        8,
        title = 0,
        width = 16,
        height = 24,
        min_width = 32,
        min_height = 40,
        chrome = 48,
        resizable = 52,
        initial_state = 53,
        owner = 56,
        icon_path = 64,
    );
    layout!(
        EngineHostCallbacks,
        144,
        8,
        user_data = 0,
        get_property = 8,
        set_property = 16,
        can_execute = 24,
        execute = 32,
        convert = 40,
        list_length = 48,
        list_item = 56,
        display = 64,
        equals = 72,
        create_component = 80,
        retain = 88,
        release = 96,
        error_message = 104,
        load_resource = 112,
        report = 120,
        dispatch_posted = 128,
        window_event = 136,
    );
    layout!(
        EngineEvent,
        272,
        8,
        event_type = 0,
        key = 16,
        code = 32,
        text = 48,
        value = 64,
        target = 80,
        current_target = 88,
        pointer_id = 96,
        modifiers = 104,
        location = 108,
        pointer_type = 112,
        buttons = 116,
        delta_mode = 120,
        button = 124,
        client_x = 128,
        client_y = 136,
        page_x = 144,
        page_y = 152,
        screen_x = 160,
        screen_y = 168,
        offset_x = 176,
        offset_y = 184,
        delta_x = 192,
        delta_y = 200,
        pressure = 208,
        tangential_pressure = 216,
        tilt_x = 224,
        tilt_y = 232,
        twist = 240,
        altitude = 248,
        azimuth = 256,
        cancelable = 264,
        default_prevented = 265,
        repeat = 266,
        is_composing = 267,
        is_primary = 268,
    );
}

#[test]
fn pending_window_roots_are_released_during_unwinding() {
    use crate::{PendingRequests, Request};
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn open(root: u64) -> Request {
        Request::Open {
            id: root,
            uri: String::new(),
            root,
        }
    }

    let released = RefCell::new(Vec::new());
    let release = |root| released.borrow_mut().push(root);
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut pending = PendingRequests::new(vec![open(1), open(2), open(0), open(3)], &release);
        let Some(Request::Open { root, .. }) = pending.next() else {
            panic!("expected open")
        };
        assert_eq!(root, 1);
        panic!("window creation failed");
    }));
    assert!(result.is_err());
    assert_eq!(*released.borrow(), [2, 3]);

    released.borrow_mut().clear();
    for request in PendingRequests::new(vec![open(4)], &release) {
        if let Request::Open { root, .. } = request {
            release(root);
        }
    }
    assert_eq!(*released.borrow(), [4]);
}
