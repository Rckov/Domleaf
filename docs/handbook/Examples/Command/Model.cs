using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class CommandModel : ObservableObject
{
    public CommandModel()
    {
        Increment = new RelayCommand(() => Count++);
        IncrementOnKey = HandleKey;
    }

    public IRelayCommand Increment { get; }
    public Action<DomEvent> IncrementOnKey { get; }

    [ObservableProperty]
    public partial int Count { get; private set; }

    private void HandleKey(DomEvent e)
    {
        const EventModifiers locks = EventModifiers.CapsLock | EventModifiers.NumLock;
        if (e.IsComposing || (e.Modifiers & ~locks) != 0 || e.Key is not ("Enter" or " "))
        {
            return;
        }

        e.PreventDefault();
        if (!e.Repeat)
        {
            Increment.Execute(null);
        }
    }
}