using Domleaf.Dom;
namespace Domleaf.Handbook.Views;

internal static class Keyboard
{
    internal static bool Unmodified(DomEvent e) =>
        (e.Modifiers & (EventModifiers.Alt | EventModifiers.Control | EventModifiers.Meta | EventModifiers.Shift | EventModifiers.AltGraph)) == 0;
}