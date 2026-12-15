use blitz_traits::events::{
    BlitzImeEvent, BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, DomEvent, DomEventData,
    DomEventKind, PointerCoords,
};
use keyboard_types::Modifiers;

/// A snapshot of an event. Node identifiers belong to its callback's document.
/// Preventing a cancelable event skips its default action, not changes that already occurred.
/// Fields for other event families are empty or zero. Modifier bits are Shift=1, Control=2,
/// Alt=4, Meta=8, CapsLock=16, NumLock=32 and AltGraph=64. Pointer types are none=0,
/// mouse=1, pen=2 and touch=3; only touch has a numeric pointer id in the engine.
/// Wheel deltas are pixels when `delta_mode` is 0 and lines when it is 1.
#[derive(Clone, Debug, Default)]
pub struct Event {
    /// DOM event name.
    pub name: &'static str,

    /// Original target node identifier.
    pub target: u64,

    /// Identifier of the node handling this event.
    pub current_target: u64,

    /// Whether a handler can suppress the default action.
    pub cancelable: bool,

    /// Whether the default action has been suppressed.
    pub default_prevented: bool,

    /// Logical key value.
    pub key: String,

    /// Physical key code.
    pub code: String,

    /// Text supplied by the input event.
    pub text: String,

    /// Reported control value.
    pub value: String,

    /// Modifier and lock states at dispatch.
    pub modifiers: u32,

    /// Keyboard location, distinguishing left, right and keypad keys where available.
    pub location: u32,

    /// Whether this key event is a repeat.
    pub repeat: bool,

    /// Whether the event occurred during text composition.
    pub is_composing: bool,

    /// Device category reported for a pointer event.
    pub pointer_type: u32,

    /// Identifier of the pointer that produced the event.
    pub pointer_id: u64,

    /// Whether this is the primary pointer for its device type.
    pub is_primary: bool,

    /// Button associated with this event.
    pub button: i32,

    /// Bit mask of pressed pointer buttons.
    pub buttons: u32,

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

    /// Units used for wheel deltas.
    pub delta_mode: u32,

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
}

impl Event {
    /// Suppresses the default action if this event is cancelable.
    pub fn prevent_default(&mut self) {
        if self.cancelable {
            self.default_prevented = true;
        }
    }

    pub(crate) fn synthetic(kind: DomEventKind, target: u64) -> Self {
        Self {
            name: match kind {
                DomEventKind::Click => "click",
                DomEventKind::Input => "input",
                _ => unreachable!("only control click and input events are synthesized"),
            },
            target,
            cancelable: kind == DomEventKind::Click,
            ..Self::default()
        }
    }

    pub(crate) fn from_dom(event: &DomEvent) -> Self {
        let mut snapshot = Self {
            name: event.data.name(),
            target: event.target.as_u64(),
            cancelable: event.cancelable,
            ..Self::default()
        };
        match &event.data {
            DomEventData::KeyDown(key) | DomEventData::KeyUp(key) | DomEventData::KeyPress(key) => {
                snapshot.key = key.key.to_string();
                snapshot.code = key.code.to_string();
                snapshot.text = key.text.as_deref().unwrap_or_default().to_owned();
                snapshot.modifiers = modifiers(key.modifiers);
                snapshot.location = key.location as u32;
                snapshot.repeat = key.is_auto_repeating;
                snapshot.is_composing = key.is_composing;
            }
            DomEventData::PointerMove(pointer)
            | DomEventData::PointerDown(pointer)
            | DomEventData::PointerUp(pointer)
            | DomEventData::PointerCancel(pointer)
            | DomEventData::PointerEnter(pointer)
            | DomEventData::PointerLeave(pointer)
            | DomEventData::PointerOver(pointer)
            | DomEventData::PointerOut(pointer)
            | DomEventData::MouseMove(pointer)
            | DomEventData::MouseDown(pointer)
            | DomEventData::MouseUp(pointer)
            | DomEventData::MouseEnter(pointer)
            | DomEventData::MouseLeave(pointer)
            | DomEventData::MouseOver(pointer)
            | DomEventData::MouseOut(pointer)
            | DomEventData::TouchStart(pointer)
            | DomEventData::TouchEnd(pointer)
            | DomEventData::TouchMove(pointer)
            | DomEventData::TouchCancel(pointer)
            | DomEventData::Click(pointer)
            | DomEventData::DoubleClick(pointer)
            | DomEventData::ContextMenu(pointer) => snapshot.pointer(pointer),
            DomEventData::Wheel(wheel) => {
                snapshot.coords(&wheel.coords);
                snapshot.modifiers = modifiers(wheel.mods);
                snapshot.buttons = u32::from(wheel.buttons.bits());
                snapshot.offset_x = f64::from(wheel.element.x);
                snapshot.offset_y = f64::from(wheel.element.y);
                (snapshot.delta_mode, snapshot.delta_x, snapshot.delta_y) = match wheel.delta {
                    BlitzWheelDelta::Pixels(x, y) => (0, x, y),
                    BlitzWheelDelta::Lines(x, y) => (1, x, y),
                };
            }
            DomEventData::Input(input) => snapshot.value.clone_from(&input.value),
            DomEventData::Ime(BlitzImeEvent::Preedit(text, _)) => {
                snapshot.text.clone_from(text);
                snapshot.is_composing = true;
            }
            DomEventData::Ime(BlitzImeEvent::Commit(text)) => snapshot.text.clone_from(text),
            _ => {}
        }
        snapshot
    }

    fn coords(&mut self, coords: &PointerCoords) {
        self.client_x = f64::from(coords.client_x);
        self.client_y = f64::from(coords.client_y);
        self.page_x = f64::from(coords.page_x);
        self.page_y = f64::from(coords.page_y);
        self.screen_x = f64::from(coords.screen_x);
        self.screen_y = f64::from(coords.screen_y);
    }

    fn pointer(&mut self, pointer: &BlitzPointerEvent) {
        self.coords(&pointer.coords);
        (self.pointer_type, self.pointer_id) = match pointer.id {
            BlitzPointerId::Mouse => (1, 0),
            BlitzPointerId::Pen => (2, 0),
            BlitzPointerId::Finger(id) => (3, id),
        };
        self.is_primary = pointer.is_primary;
        self.button = pointer.button as i32;
        self.buttons = u32::from(pointer.buttons.bits());
        self.modifiers = modifiers(pointer.mods);
        self.offset_x = f64::from(pointer.element.x);
        self.offset_y = f64::from(pointer.element.y);
        self.pressure = pointer.details.pressure;
        self.tangential_pressure = f64::from(pointer.details.tangential_pressure);
        self.tilt_x = f64::from(pointer.details.tilt_x);
        self.tilt_y = f64::from(pointer.details.tilt_y);
        self.twist = f64::from(pointer.details.twist);
        self.altitude = pointer.details.altitude;
        self.azimuth = pointer.details.azimuth;
    }
}

fn modifiers(value: Modifiers) -> u32 {
    let mut bits = 0;
    for (flag, bit) in [
        (Modifiers::SHIFT, 1),
        (Modifiers::CONTROL, 2),
        (Modifiers::ALT, 4),
        (Modifiers::META, 8),
        (Modifiers::CAPS_LOCK, 16),
        (Modifiers::NUM_LOCK, 32),
        (Modifiers::ALT_GRAPH, 64),
    ] {
        if value.contains(flag) {
            bits |= bit;
        }
    }
    bits
}
