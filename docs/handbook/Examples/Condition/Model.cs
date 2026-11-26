using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class ConditionModel : ObservableObject
{
    public Action<DomEvent> ToggleOnSpace => HandleKey;

    [ObservableProperty]
    public partial bool Expanded { get; set; }

    private void HandleKey(DomEvent e)
    {
        const EventModifiers locks = EventModifiers.CapsLock | EventModifiers.NumLock;
        if (e.IsComposing || (e.Modifiers & ~locks) != 0 || e.Key != " ")
        {
            return;
        }

        e.PreventDefault();
        if (!e.Repeat)
        {
            Expanded = !Expanded;
        }
    }
}