using Domleaf.Binding;
using Domleaf.Dom;
using System;

namespace Domleaf.Handbook;

[BindableModel]
internal class FocusModel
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