use crate::{
    EngineAttribute, EngineBytes, EngineHostCallbacks, EngineStringView, EngineValue,
    EngineWindowOptions,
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
    assert_eq!(size_of::<EngineHostCallbacks>(), 144);
}
