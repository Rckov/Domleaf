use crate::{
    EngineAttribute, EngineBytes, EngineHostCallbacks, EngineStringView, EngineValue,
    EngineWindowOptions, EngineEvent, EngineNodes, EnginePoint, EngineRect,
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

    layout!(EngineBytes, 16, 8,
        data = 0, length = 8,
    );
    layout!(EngineStringView, 16, 8,
        data = 0, length = 8,
    );
    layout!(EngineValue, 48, 8,
        kind = 0, boolean = 4, integer = 8, number = 16, text = 24, object = 40,
    );
    layout!(EngineAttribute, 32, 8,
        name = 0, value = 16,
    );
    layout!(EngineNodes, 16, 8,
        data = 0, length = 8,
    );
    layout!(EnginePoint, 16, 8,
        x = 0, y = 8,
    );
    layout!(EngineRect, 32, 8,
        x = 0, y = 8, width = 16, height = 24,
    );
    layout!(EngineWindowOptions, 56, 8,
        title = 0, width = 16, height = 20, min_width = 24, min_height = 28, chrome = 32,
        resizable = 36, maximized = 37, icon_path = 40,
    );
    layout!(EngineHostCallbacks, 152, 8,
        user_data = 0, get_property = 8, set_property = 16, can_execute = 24,
        execute = 32, convert = 40, list_length = 48, list_item = 56, display = 64,
        equals = 72, create_component = 80, retain = 88, release = 96,
        error_message = 104, load_resource = 112, report = 120, dispatch_posted = 128,
        window_closed = 136, update_dom = 144,
    );
    layout!(EngineEvent, 272, 8,
        event_type = 0, key = 16, code = 32, text = 48, value = 64, target = 80,
        current_target = 88, pointer_id = 96, modifiers = 104, location = 108,
        pointer_type = 112, buttons = 116, delta_mode = 120, button = 124, client_x = 128,
        client_y = 136, page_x = 144, page_y = 152, screen_x = 160, screen_y = 168,
        offset_x = 176, offset_y = 184, delta_x = 192, delta_y = 200, pressure = 208,
        tangential_pressure = 216, tilt_x = 224, tilt_y = 232, twist = 240,
        altitude = 248, azimuth = 256, cancelable = 264, default_prevented = 265,
        repeat = 266, is_composing = 267, is_primary = 268,
    );
}

#[test]
fn pending_window_roots_are_released_during_unwinding() {
    use crate::{PendingRequests, Request};
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn open(root: u64) -> Request {
        let empty = EngineStringView {
            data: std::ptr::null(),
            length: 0,
        };
        let options = EngineWindowOptions {
            title: empty,
            width: 100,
            height: 100,
            min_width: 0,
            min_height: 0,
            chrome: crate::DOMLEAF_CHROME_NATIVE,
            resizable: 1,
            maximized: 0,
            icon_path: empty,
        };
        // SAFETY: Both string views are empty; no memory is dereferenced.
        let options = unsafe { crate::app::WindowOptions::read(options) }
            .unwrap_or_else(|error| panic!("{}", error.message));
        Request::Open {
            id: root,
            html: String::new(),
            uri: String::new(),
            root,
            options,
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
