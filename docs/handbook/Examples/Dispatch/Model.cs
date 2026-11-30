using Domleaf.Binding;
using Domleaf.Threading;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class DispatchModel(Application app) : ObservableObject
{
    public IRelayCommand Enqueue => field ??= new RelayCommand(EnqueueDraft);

    [ObservableProperty]
    public partial string Draft { get; set; } = "build-042";

    [ObservableProperty]
    public partial string Delivered { get; private set; } = "—";

    private void EnqueueDraft()
    {
        string message = Draft;
        app.Dispatcher.Post(() => Delivered = message);
    }
}