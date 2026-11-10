use std::sync::Mutex;

use blitz_traits::shell::{ClipboardError, ShellProvider};
use cursor_icon::CursorIcon;

use crate::Rect;

/// A CSS `cursor` keyword requested by the document.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Cursor {
    #[default]
    Default,
    /// `cursor: none`.
    None,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    EResize,
    NResize,
    NeResize,
    NwResize,
    SResize,
    SeResize,
    SwResize,
    WResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ColResize,
    RowResize,
    AllScroll,
    ZoomIn,
    ZoomOut,
}

/// Requests a document made to its host since they were last taken.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellRequests {
    /// The document needs another frame, for example to advance a caret or animation.
    pub redraw: bool,
    /// The cursor to show over the document.
    pub cursor: Option<Cursor>,
    /// Whether text input with an input method is active.
    pub ime_enabled: Option<bool>,
    /// The caret area in document coordinates where an input method shows its candidates.
    pub ime_area: Option<Rect>,
    /// Text the document copied to the clipboard.
    pub clipboard_text: Option<String>,
    /// The document asks for the clipboard text; deliver it as `InputEvent::TextInput`.
    pub clipboard_requested: bool,
    /// The document title changed.
    pub title: Option<String>,
}

/// Collects the shell requests of one document.
///
/// Blitz requires `Send + Sync`; the lock is never contended because only the owning thread
/// drives the document.
#[derive(Default)]
pub(crate) struct DocumentShell {
    requests: Mutex<ShellRequests>,
}

impl DocumentShell {
    pub(crate) fn take(&self) -> ShellRequests {
        self.update(std::mem::take)
    }

    fn update<T>(&self, change: impl FnOnce(&mut ShellRequests) -> T) -> T {
        // A poisoned lock still holds consistent plain data, so keep using it.
        let mut requests = self
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut requests)
    }
}

impl ShellProvider for DocumentShell {
    fn request_redraw(&self) {
        self.update(|requests| requests.redraw = true);
    }

    fn set_cursor(&self, icon: Option<CursorIcon>) {
        self.update(|requests| requests.cursor = Some(icon.map_or(Cursor::None, cursor)));
    }

    fn set_window_title(&self, title: String) {
        self.update(|requests| requests.title = Some(title));
    }

    fn set_ime_enabled(&self, is_enabled: bool) {
        self.update(|requests| requests.ime_enabled = Some(is_enabled));
    }

    fn set_ime_cursor_area(&self, x: f32, y: f32, width: f32, height: f32) {
        let area = Rect::new(
            f64::from(x),
            f64::from(y),
            f64::from(width),
            f64::from(height),
        );
        self.update(|requests| requests.ime_area = Some(area));
    }

    fn request_clipboard_text(&self) -> Result<(), ClipboardError> {
        self.update(|requests| requests.clipboard_requested = true);
        Ok(())
    }

    fn set_clipboard_text(&self, text: String) -> Result<(), ClipboardError> {
        self.update(|requests| requests.clipboard_text = Some(text));
        Ok(())
    }
}

fn cursor(icon: CursorIcon) -> Cursor {
    match icon {
        CursorIcon::Default => Cursor::Default,
        CursorIcon::ContextMenu => Cursor::ContextMenu,
        CursorIcon::Help => Cursor::Help,
        CursorIcon::Pointer => Cursor::Pointer,
        CursorIcon::Progress => Cursor::Progress,
        CursorIcon::Wait => Cursor::Wait,
        CursorIcon::Cell => Cursor::Cell,
        CursorIcon::Crosshair => Cursor::Crosshair,
        CursorIcon::Text => Cursor::Text,
        CursorIcon::VerticalText => Cursor::VerticalText,
        CursorIcon::Alias => Cursor::Alias,
        CursorIcon::Copy => Cursor::Copy,
        CursorIcon::Move => Cursor::Move,
        CursorIcon::NoDrop => Cursor::NoDrop,
        CursorIcon::NotAllowed => Cursor::NotAllowed,
        CursorIcon::Grab => Cursor::Grab,
        CursorIcon::Grabbing => Cursor::Grabbing,
        CursorIcon::EResize => Cursor::EResize,
        CursorIcon::NResize => Cursor::NResize,
        CursorIcon::NeResize => Cursor::NeResize,
        CursorIcon::NwResize => Cursor::NwResize,
        CursorIcon::SResize => Cursor::SResize,
        CursorIcon::SeResize => Cursor::SeResize,
        CursorIcon::SwResize => Cursor::SwResize,
        CursorIcon::WResize => Cursor::WResize,
        CursorIcon::EwResize => Cursor::EwResize,
        CursorIcon::NsResize => Cursor::NsResize,
        CursorIcon::NeswResize => Cursor::NeswResize,
        CursorIcon::NwseResize => Cursor::NwseResize,
        CursorIcon::ColResize => Cursor::ColResize,
        CursorIcon::RowResize => Cursor::RowResize,
        CursorIcon::AllScroll => Cursor::AllScroll,
        CursorIcon::ZoomIn => Cursor::ZoomIn,
        CursorIcon::ZoomOut => Cursor::ZoomOut,
        // Blitz maps only CSS keywords, which all appear above; the remaining platform
        // cursors such as `DndAsk` cannot be requested by a document.
        _ => Cursor::Default,
    }
}
