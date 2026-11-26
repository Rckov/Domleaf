using System.Windows.Input;

namespace Domleaf.Handbook.Views;

internal static class Keyboard
{
    internal static bool Unmodified(DomEvent e) =>
        (e.Modifiers & (EventModifiers.Alt | EventModifiers.Control | EventModifiers.Meta | EventModifiers.Shift | EventModifiers.AltGraph)) == 0;

    internal static bool Activate(DomEvent e)
    {
        if (e.Key is not ("Enter" or " ") || !Unmodified(e) || e.IsComposing || e.Repeat)
        {
            return false;
        }

        e.PreventDefault();
        return true;
    }

    internal static void ActivateButton(DomEvent e)
    {
        if (e.Parameter is ICommand command)
        {
            ActivateCommand(e, command);
        }
    }

    internal static void ActivateCommand(DomEvent e, ICommand command, object? parameter = null)
    {
        if (Activate(e) && command.CanExecute(parameter))
        {
            command.Execute(parameter);
        }
    }
}