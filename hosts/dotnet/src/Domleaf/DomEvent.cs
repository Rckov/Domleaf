using Domleaf.Interop;

namespace Domleaf;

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

    public Document Document { get; }

    public Node? Target { get; }

    public Node? CurrentTarget { get; }

    public object? Parameter { get; }

    public string Type { get; }

    public string Key { get; }

    public string Code { get; }

    public string Text { get; }

    public string Value { get; }

    public ulong PointerId { get; }

    public EventModifiers Modifiers { get; }

    public uint Location { get; }

    public PointerType PointerType { get; }

    public uint Buttons { get; }

    public ScrollDeltaMode DeltaMode { get; }

    public int Button { get; }

    public double ClientX { get; }

    public double ClientY { get; }

    public double PageX { get; }

    public double PageY { get; }

    public double ScreenX { get; }

    public double ScreenY { get; }

    public double OffsetX { get; }

    public double OffsetY { get; }

    public double DeltaX { get; }

    public double DeltaY { get; }

    public double Pressure { get; }

    public double TangentialPressure { get; }

    public double TiltX { get; }

    public double TiltY { get; }

    public double Twist { get; }

    public double Altitude { get; }

    public double Azimuth { get; }

    public bool Cancelable { get; }

    public bool Repeat { get; }

    public bool IsComposing { get; }

    public bool IsPrimary { get; }

    public bool DefaultPrevented { get; private set; }

    /// <summary>Prevents a cancelable event's default action. Has no effect for noncancelable events.</summary>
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