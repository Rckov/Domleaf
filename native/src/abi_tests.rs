use crate::{
    EngineAttribute, EngineBytes, EngineHostCallbacks, EngineStringView, EngineValue,
    EngineWindowOptions, EngineEvent, EngineNodes, EnginePoint, EngineRect,
};
use std::mem::{offset_of, size_of};

#[test]
fn windows_x64_c_layout() {
    assert_eq!(size_of::<EngineBytes>(), 16);
    assert_eq!(size_of::<EngineStringView>(), 16);
    assert_eq!(size_of::<EngineValue>(), 48);
    assert_eq!(offset_of!(EngineValue, integer), 8);
    assert_eq!(offset_of!(EngineValue, text), 24);
    assert_eq!(offset_of!(EngineValue, object), 40);
    assert_eq!(size_of::<EngineAttribute>(), 32);
    assert_eq!(size_of::<EngineWindowOptions>(), 56);
    assert_eq!(offset_of!(EngineWindowOptions, icon_path), 40);
    assert_eq!(size_of::<EngineHostCallbacks>(), 152);
    assert_eq!(size_of::<EngineEvent>(), 272);
    assert_eq!(offset_of!(EngineEvent, target), 80);
    assert_eq!(offset_of!(EngineEvent, modifiers), 104);
    assert_eq!(offset_of!(EngineEvent, client_x), 128);
    assert_eq!(offset_of!(EngineEvent, cancelable), 264);
    assert_eq!(size_of::<EngineNodes>(), 16);
    assert_eq!(size_of::<EnginePoint>(), 16);
    assert_eq!(size_of::<EngineRect>(), 32);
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
