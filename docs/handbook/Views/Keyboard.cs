namespace Domleaf.Handbook;

internal static class Keyboard
{
    internal static bool Unmodified(DomEvent e) =>
        (e.Modifiers & (EventModifiers.Alt | EventModifiers.Control | EventModifiers.Meta | EventModifiers.Shift | EventModifiers.AltGraph)) == 0;

    internal static bool Activate(DomEvent e)
    {
        if (e.Key is not ("Enter" or " ") || !Unmodified(e) || e.Repeat)
        {
            return false;
        }

        e.PreventDefault();
        return true;
    }
}