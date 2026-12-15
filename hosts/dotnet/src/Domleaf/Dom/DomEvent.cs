using Domleaf.Interop;

namespace Domleaf.Dom;

/// <summary>
/// A copied event snapshot. Parameter is the markup command argument. Document and nodes are usable
/// only on the UI thread during the handler. Coordinates are CSS pixels; unrelated fields are empty or zero.
/// </summary>
public sealed class DomEvent
{
    internal DomEvent(NativeEvent value, Document document, object? parameter)
    {
        Document = document;
        Parameter = parameter;
        Target = value.Target == 0 ? null : new Node(document, value.Target);
        CurrentTarget = value.CurrentTarget == 0 ? null : new Node(document, value.CurrentTarget);
        DefaultPrevented = value.DefaultPrevented != 0;
        Type = ValueMarshaller.Decode(value.Type);
        Key = ValueMarshaller.Decode(value.Key);
        Code = ValueMarshaller.Decode(value.Code);
        Text = ValueMarshaller.Decode(value.Text);
        Value = ValueMarshaller.Decode(value.Value);
        PointerId = value.PointerId;
        Modifiers = (EventModifiers)value.Modifiers;
        Location = value.Location;
        PointerType = (PointerType)value.PointerType;
        Buttons = value.Buttons;
        DeltaMode = (ScrollDeltaMode)value.DeltaMode;
        Button = value.Button;
        ClientX = value.ClientX;
        ClientY = value.ClientY;
        PageX = value.PageX;
        PageY = value.PageY;
        ScreenX = value.ScreenX;
        ScreenY = value.ScreenY;
        OffsetX = value.OffsetX;
        OffsetY = value.OffsetY;
        DeltaX = value.DeltaX;
        DeltaY = value.DeltaY;
        Pressure = value.Pressure;
        TangentialPressure = value.TangentialPressure;
        TiltX = value.TiltX;
        TiltY = value.TiltY;
        Twist = value.Twist;
        Altitude = value.Altitude;
        Azimuth = value.Azimuth;
        Cancelable = value.Cancelable != 0;
        Repeat = value.Repeat != 0;
        IsComposing = value.IsComposing != 0;
        IsPrimary = value.IsPrimary != 0;
    }

    /// <summary>
    /// Document available for the duration of the handler.
    /// </summary>
    public Document Document
    {
        get;
    }

    /// <summary>
    /// Original event target, if present.
    /// </summary>
    public Node? Target
    {
        get;
    }

    /// <summary>
    /// Node whose handler is running, if present.
    /// </summary>
    public Node? CurrentTarget
    {
        get;
    }

    /// <summary>
    /// Argument supplied by the command binding.
    /// </summary>
    public object? Parameter
    {
        get;
    }

    /// <summary>
    /// DOM event name.
    /// </summary>
    public string Type
    {
        get;
    }

    /// <summary>
    /// Logical key value.
    /// </summary>
    public string Key
    {
        get;
    }

    /// <summary>
    /// Physical key code.
    /// </summary>
    public string Code
    {
        get;
    }

    /// <summary>
    /// Text supplied by the input event.
    /// </summary>
    public string Text
    {
        get;
    }

    /// <summary>
    /// Value reported by the event.
    /// </summary>
    public string Value
    {
        get;
    }

    /// <summary>
    /// Identifier of the pointer that produced the event.
    /// </summary>
    public ulong PointerId
    {
        get;
    }

    /// <summary>
    /// Modifier and lock states at dispatch.
    /// </summary>
    public EventModifiers Modifiers
    {
        get;
    }

    /// <summary>
    /// Keyboard location, distinguishing left, right and keypad keys where available.
    /// </summary>
    public uint Location
    {
        get;
    }

    /// <summary>
    /// Device category reported for a pointer event.
    /// </summary>
    public PointerType PointerType
    {
        get;
    }

    /// <summary>
    /// Bit mask of pressed pointer buttons.
    /// </summary>
    public uint Buttons
    {
        get;
    }

    /// <summary>
    /// Units used for wheel deltas.
    /// </summary>
    public ScrollDeltaMode DeltaMode
    {
        get;
    }

    /// <summary>
    /// Button associated with this event.
    /// </summary>
    public int Button
    {
        get;
    }

    /// <summary>
    /// Horizontal pointer coordinate in CSS pixels relative to the viewport.
    /// </summary>
    public double ClientX
    {
        get;
    }

    /// <summary>
    /// Vertical pointer coordinate in CSS pixels relative to the viewport.
    /// </summary>
    public double ClientY
    {
        get;
    }

    /// <summary>
    /// Horizontal pointer coordinate in CSS pixels relative to the page.
    /// </summary>
    public double PageX
    {
        get;
    }

    /// <summary>
    /// Vertical pointer coordinate in CSS pixels relative to the page.
    /// </summary>
    public double PageY
    {
        get;
    }

    /// <summary>
    /// Horizontal pointer coordinate in CSS pixels relative to the screen.
    /// </summary>
    public double ScreenX
    {
        get;
    }

    /// <summary>
    /// Vertical pointer coordinate in CSS pixels relative to the screen.
    /// </summary>
    public double ScreenY
    {
        get;
    }

    /// <summary>
    /// Horizontal pointer coordinate in CSS pixels relative to the target.
    /// </summary>
    public double OffsetX
    {
        get;
    }

    /// <summary>
    /// Vertical pointer coordinate in CSS pixels relative to the target.
    /// </summary>
    public double OffsetY
    {
        get;
    }

    /// <summary>
    /// Horizontal wheel movement in the units given by DeltaMode.
    /// </summary>
    public double DeltaX
    {
        get;
    }

    /// <summary>
    /// Vertical wheel movement in the units given by DeltaMode.
    /// </summary>
    public double DeltaY
    {
        get;
    }

    /// <summary>
    /// Normalized pointer pressure.
    /// </summary>
    public double Pressure
    {
        get;
    }

    /// <summary>
    /// Normalized tangential pointer pressure.
    /// </summary>
    public double TangentialPressure
    {
        get;
    }

    /// <summary>
    /// Pen tilt about the horizontal axis in degrees.
    /// </summary>
    public double TiltX
    {
        get;
    }

    /// <summary>
    /// Pen tilt about the vertical axis in degrees.
    /// </summary>
    public double TiltY
    {
        get;
    }

    /// <summary>
    /// Rotation about the pen axis in degrees.
    /// </summary>
    public double Twist
    {
        get;
    }

    /// <summary>
    /// Pen altitude angle in radians.
    /// </summary>
    public double Altitude
    {
        get;
    }

    /// <summary>
    /// Pen azimuth angle in radians.
    /// </summary>
    public double Azimuth
    {
        get;
    }

    /// <summary>
    /// Whether a handler can suppress the default action.
    /// </summary>
    public bool Cancelable
    {
        get;
    }

    /// <summary>
    /// Whether this key event is a repeat.
    /// </summary>
    public bool Repeat
    {
        get;
    }

    /// <summary>
    /// Whether the event occurred during text composition.
    /// </summary>
    public bool IsComposing
    {
        get;
    }

    /// <summary>
    /// Whether this is the primary pointer for its device type.
    /// </summary>
    public bool IsPrimary
    {
        get;
    }

    /// <summary>
    /// Whether the default action has been suppressed.
    /// </summary>
    public bool DefaultPrevented
    {
        get; private set;
    }

    /// <summary>
    /// Prevents a cancelable event's default action. Has no effect for noncancelable events.
    /// </summary>
    /// <exception cref="InvalidOperationException">The handler has returned or this is not the UI thread.</exception>
    public void PreventDefault()
    {
        _ = Document.Handle;
        if (Cancelable)
        {
            DefaultPrevented = true;
        }
    }
}