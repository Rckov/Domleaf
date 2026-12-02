using Domleaf.Dom;
using Domleaf.Handbook.ViewModels;

namespace Domleaf.Handbook.Views;

internal static class PreferencesDialog
{
    internal static void KeepFocus(DomEvent e)
    {
        Node? dialog = e.Document.QuerySelector("#preferences-dialog");
        if (dialog is null)
        {
            return;
        }

        for (Node? node = e.Target; node is not null; node = node.Parent)
        {
            if (node == dialog)
            {
                return;
            }
        }

        dialog.QuerySelector("#settings-close")?.Focus();
    }

    internal static void HandleKeyDown(DomEvent e, HandbookViewModel model)
    {
        if (e.Key == "Escape")
        {
            e.PreventDefault();
            model.CloseSettingsCommand.Execute(null);
            return;
        }

        if (e.Key != "Tab")
        {
            return;
        }

        e.PreventDefault();
        (string previous, string next) = e.Target?.GetAttribute("id") switch
        {
            "settings-close" => ("#setting-language", "#setting-theme"),
            "setting-theme" => ("#settings-close", "#setting-language"),
            "setting-language" => ("#setting-theme", "#settings-close"),
            _ => ("#setting-language", "#settings-close")
        };
        e.Document.QuerySelector(e.Modifiers.HasFlag(EventModifiers.Shift) ? previous : next)?.Focus();
    }
}