using System;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class FocusModel
{
    public Action<DomEvent> HandleKey { get; } = FocusFilterOnEscape;

    private static void FocusFilterOnEscape(DomEvent e)
    {
        if (e.Key != "Escape")
        {
            return;
        }

        e.PreventDefault();
        e.Document.QuerySelector("#filter")?.Focus();
    }
}