package org.domleaf;

import static org.domleaf.Abi.*;

import java.lang.foreign.MemorySegment;

/** A copied event snapshot. Document and nodes are usable only on the UI thread during the handler. Coordinates are CSS pixels; unrelated fields are empty or zero. */
public final class DomEvent {
    /** Modifier keys and lock states recorded for the event. */
    public enum Modifier {
        /** The Shift key is active. */
        SHIFT,
        /** The Control key is active. */
        CONTROL,
        /** The Alt key is active. */
        ALT,
        /** The platform Meta key is active. */
        META,
        /** Caps Lock is on. */
        CAPS_LOCK,
        /** Num Lock is on. */
        NUM_LOCK,
        /** The Alt Graph modifier is active. */
        ALT_GRAPH
    }

    /** Device category reported for a pointer event. */
    public enum PointerType {
        /** No value is set. */
        NONE,
        /** Input from a mouse. */
        MOUSE,
        /** Input from a pen. */
        PEN,
        /** Input from a touch surface. */
        TOUCH
    }

    /** Units for wheel deltas. */
    public enum DeltaMode {
        /** Wheel deltas are measured in pixels. */
        PIXELS,
        /** Wheel deltas are measured in lines. */
        LINES
    }

    /** Document available for the duration of the handler. */
    public final Document document;
    /** DOM event name. */
    public final String type;
    /** Logical key value. */
    public final String key;
    /** Physical key code. */
    public final String code;
    /** Text supplied by the input event. */
    public final String text;
    /** Value reported by the event. */
    public final String value;
    /** Original event target, if present. */
    public final Node target;
    /** Node whose handler is running, if present. */
    public final Node currentTarget;
    /** Identifier of the pointer that produced the event. */
    public final long pointerId;
    /** Modifier and lock states at dispatch. */
    public final java.util.Set<Modifier> modifiers;
    /** Keyboard location, distinguishing left, right and keypad keys where available. */
    public final int location;
    /** Device category reported for a pointer event. */
    public final PointerType pointerType;
    /** Bit mask of pressed pointer buttons. */
    public final int buttons;
    /** Units used for wheel deltas. */
    public final DeltaMode deltaMode;
    /** Button associated with this event. */
    public final int button;
    /** Horizontal pointer coordinate in CSS pixels relative to the viewport. */
    public final double clientX;
    /** Vertical pointer coordinate in CSS pixels relative to the viewport. */
    public final double clientY;
    /** Horizontal pointer coordinate in CSS pixels relative to the page. */
    public final double pageX;
    /** Vertical pointer coordinate in CSS pixels relative to the page. */
    public final double pageY;
    /** Horizontal pointer coordinate in CSS pixels relative to the screen. */
    public final double screenX;
    /** Vertical pointer coordinate in CSS pixels relative to the screen. */
    public final double screenY;
    /** Horizontal pointer coordinate in CSS pixels relative to the target. */
    public final double offsetX;
    /** Vertical pointer coordinate in CSS pixels relative to the target. */
    public final double offsetY;
    /** Horizontal wheel movement in the units given by deltaMode. */
    public final double deltaX;
    /** Vertical wheel movement in the units given by deltaMode. */
    public final double deltaY;
    /** Normalized pointer pressure. */
    public final double pressure;
    /** Normalized tangential pointer pressure. */
    public final double tangentialPressure;
    /** Pen tilt about the horizontal axis in degrees. */
    public final double tiltX;
    /** Pen tilt about the vertical axis in degrees. */
    public final double tiltY;
    /** Rotation about the pen axis in degrees. */
    public final double twist;
    /** Pen altitude angle in radians. */
    public final double altitude;
    /** Pen azimuth angle in radians. */
    public final double azimuth;
    /** Whether a handler can suppress the default action. */
    public final boolean cancelable;
    private boolean defaultPrevented;
    /** Whether this key event is a repeat. */
    public final boolean repeat;
    /** Whether the event occurred during text composition. */
    public final boolean isComposing;
    /** Whether this is the primary pointer for its device type. */
    public final boolean isPrimary;

    DomEvent(Document document, MemorySegment pointer) {
        this.document = document;
        var e = pointer.reinterpret(EVENT.byteSize());
        type = Abi.text(e.asSlice(0, 16));
        key = Abi.text(e.asSlice(16, 16));
        code = Abi.text(e.asSlice(32, 16));
        text = Abi.text(e.asSlice(48, 16));
        value = Abi.text(e.asSlice(64, 16));
        target = node(document, e.get(J, 80));
        currentTarget = node(document, e.get(J, 88));
        pointerId = e.get(J, 96);
        var pressed = java.util.EnumSet.noneOf(Modifier.class);
        for (Modifier flag : Modifier.values())
            if ((e.get(U, 104) & (1 << flag.ordinal())) != 0) pressed.add(flag);
        modifiers = java.util.Set.copyOf(pressed);
        location = e.get(U, 108);
        pointerType = PointerType.values()[e.get(U, 112)];
        buttons = e.get(U, 116);
        deltaMode = DeltaMode.values()[e.get(U, 120)];
        button = e.get(U, 124);
        clientX = e.get(D, 128);
        clientY = e.get(D, 136);
        pageX = e.get(D, 144);
        pageY = e.get(D, 152);
        screenX = e.get(D, 160);
        screenY = e.get(D, 168);
        offsetX = e.get(D, 176);
        offsetY = e.get(D, 184);
        deltaX = e.get(D, 192);
        deltaY = e.get(D, 200);
        pressure = e.get(D, 208);
        tangentialPressure = e.get(D, 216);
        tiltX = e.get(D, 224);
        tiltY = e.get(D, 232);
        twist = e.get(D, 240);
        altitude = e.get(D, 248);
        azimuth = e.get(D, 256);
        cancelable = e.get(B, 264) != 0;
        defaultPrevented = e.get(B, 265) != 0;
        repeat = e.get(B, 266) != 0;
        isComposing = e.get(B, 267) != 0;
        isPrimary = e.get(B, 268) != 0;
    }

    private static Node node(Document doc, long id) {
        return id == 0 ? null : new Node(doc, id);
    }

    /** {@return whether the default action has been suppressed} */
    public boolean defaultPrevented() {
        return defaultPrevented;
    }

    /**
     * Prevents a cancelable event's default action. Has no effect for noncancelable events.
     *
     * @throws DomleafException The handler has returned or this is not the UI thread.
     */
    public void preventDefault() {
        document.verifyAccess();
        if (cancelable) defaultPrevented = true;
    }
}