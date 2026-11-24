using System;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class FocusModel
{
    public Action<DomEvent> HandleKey => e =>
    {
        if (e.Key == "Escape")
        {
            e.PreventDefault();
            e.Document.QuerySelector("#filter")?.Focus();
        }
    };
}
