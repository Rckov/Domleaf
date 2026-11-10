//! Translation of Win32 keyboard messages to document input.

use engine_core::{InputEvent, Key, KeyLocation, Modifiers, NamedKey, PhysicalKey};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardState, ToUnicodeEx, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE,
    VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LWIN,
    VK_MENU, VK_NEXT, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN, VK_SHIFT,
    VK_SPACE, VK_TAB, VK_UP,
};

/// The right shift key has its own scan code; other right-hand modifiers set the extended flag.
const RIGHT_SHIFT_SCAN_CODE: u32 = 0x36;
/// `ToUnicodeEx` flag that leaves the keyboard state, including dead keys, unchanged.
const KEEP_KEYBOARD_STATE: u32 = 0x4;

fn named_key(key: VIRTUAL_KEY) -> Option<NamedKey> {
    Some(match key {
        VK_MENU => NamedKey::Alt,
        VK_DOWN => NamedKey::ArrowDown,
        VK_LEFT => NamedKey::ArrowLeft,
        VK_RIGHT => NamedKey::ArrowRight,
        VK_UP => NamedKey::ArrowUp,
        VK_BACK => NamedKey::Backspace,
        VK_CONTROL => NamedKey::Control,
        VK_DELETE => NamedKey::Delete,
        VK_END => NamedKey::End,
        VK_RETURN => NamedKey::Enter,
        VK_ESCAPE => NamedKey::Escape,
        VK_HOME => NamedKey::Home,
        VK_INSERT => NamedKey::Insert,
        VK_LWIN | VK_RWIN => NamedKey::Meta,
        VK_NEXT => NamedKey::PageDown,
        VK_PRIOR => NamedKey::PageUp,
        VK_SHIFT => NamedKey::Shift,
        VK_TAB => NamedKey::Tab,
        _ => return None,
    })
}

/// The character a key produces without Control and Alt, for shortcuts such as Ctrl+C.
fn base_character(key: u32, scan_code: u32) -> Option<String> {
    let mut state = [0u8; 256];
    // SAFETY: reads the keyboard state of this thread into a buffer of the required size.
    unsafe { GetKeyboardState(&mut state) }.ok()?;
    for modifier in [
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
    ] {
        state[usize::from(modifier.0)] = 0;
    }
    let mut buffer = [0u16; 8];
    // SAFETY: the buffers have the sizes ToUnicodeEx expects; the state is not changed.
    let written = unsafe {
        ToUnicodeEx(
            key,
            scan_code,
            &state,
            &mut buffer,
            KEEP_KEYBOARD_STATE,
            Some(GetKeyboardLayout(0)),
        )
    };
    let written = usize::try_from(written)
        .ok()
        .filter(|written| *written > 0)?;
    let text = String::from_utf16_lossy(&buffer[..written]);
    (!text.chars().any(char::is_control)).then_some(text)
}

/// Builds a key event.
///
/// Printable characters reach the document as text through `WM_CHAR`, which also covers dead
/// keys and input methods. Blitz inserts the character of a key-down event without Control or
/// Meta, so such key-downs carry no character, and the character appears on key-up and with
/// Control or Meta for shortcuts.
pub(super) fn key_event(
    wparam: WPARAM,
    lparam: LPARAM,
    pressed: bool,
    modifiers: Modifiers,
) -> InputEvent {
    let key_code = VIRTUAL_KEY(wparam.0 as u16);
    let flags = lparam.0 as u32;
    let scan_code = (flags >> 16) & 0xff;
    let extended = flags & (1 << 24) != 0;
    let location = match key_code {
        VK_SHIFT if scan_code == RIGHT_SHIFT_SCAN_CODE => KeyLocation::Right,
        VK_SHIFT => KeyLocation::Left,
        VK_CONTROL | VK_MENU if extended => KeyLocation::Right,
        VK_CONTROL | VK_MENU => KeyLocation::Left,
        VK_LWIN => KeyLocation::Left,
        VK_RWIN => KeyLocation::Right,
        _ => KeyLocation::Standard,
    };
    let shortcut = modifiers.control || modifiers.meta;
    let key = match named_key(key_code) {
        Some(named) => Key::Named(named),
        None => match base_character(u32::from(key_code.0), scan_code) {
            Some(_) if key_code == VK_SPACE && pressed && !shortcut => Key::Unidentified,
            Some(_) if key_code == VK_SPACE => Key::Named(NamedKey::Space),
            Some(text) if !pressed || shortcut => Key::Character(text),
            _ => Key::Unidentified,
        },
    };
    let physical_key = PhysicalKey::Unidentified;
    if pressed {
        InputEvent::KeyDown {
            key,
            physical_key,
            location,
            modifiers,
            repeat: flags & (1 << 30) != 0,
        }
    } else {
        InputEvent::KeyUp {
            key,
            physical_key,
            location,
            modifiers,
        }
    }
}

/// Turns one `WM_CHAR` code unit into text, joining surrogate pairs. Control characters are
/// handled as keys.
pub(super) fn character(pending: Option<&mut Option<u16>>, unit: u16) -> Option<String> {
    let pending = pending?;
    if (0xd800..0xdc00).contains(&unit) {
        *pending = Some(unit);
        return None;
    }
    let units = match pending.take() {
        Some(high) if (0xdc00..0xe000).contains(&unit) => vec![high, unit],
        _ => vec![unit],
    };
    let text = String::from_utf16(&units).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}
