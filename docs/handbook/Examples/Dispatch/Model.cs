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
    }

    public IRelayCommand Enqueue { get; }

    [ObservableProperty]
    public partial string Draft { get; set; } = "build-042";

    [ObservableProperty]
    public partial string Delivered { get; private set; } = "—";
}