using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class DispatchModel(Application app) : ObservableObject
{
    public IRelayCommand Enqueue => field ??= new RelayCommand(EnqueueDraft);
    public Action<DomEvent> EnqueueOnKey => HandleKey;

    [ObservableProperty]
    public partial string Draft { get; set; } = "build-042";

    [ObservableProperty]
    public partial string Delivered { get; private set; } = "—";

    private void EnqueueDraft()
    {
        string message = Draft;
        app.Dispatcher.Post(() => Delivered = message);
    }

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
            Enqueue.Execute(null);
        }
    }
}