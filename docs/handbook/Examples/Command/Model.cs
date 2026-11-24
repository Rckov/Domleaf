using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class CommandModel : ObservableObject
{
    public CommandModel()
    {
        Increment = new RelayCommand(() => Count++);
    }

    public IRelayCommand Increment { get; }

    [ObservableProperty]
    public partial int Count { get; private set; }
}