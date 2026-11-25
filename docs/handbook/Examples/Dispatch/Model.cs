using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class DispatchModel : ObservableObject
{
    public DispatchModel(Application app)
    {
        Enqueue = new RelayCommand(() =>
        {
            string message = Draft;
            app.Dispatcher.Post(() => Delivered = message);
        });
        EnqueueOnKey = HandleKey;
    }

    public IRelayCommand Enqueue { get; }
    public Action<DomEvent> EnqueueOnKey { get; }

    [ObservableProperty]
    public partial string Draft { get; set; } = "build-042";

    [ObservableProperty]
    public partial string Delivered { get; private set; } = "—";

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