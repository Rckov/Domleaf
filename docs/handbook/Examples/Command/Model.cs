using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class CommandModel : ObservableObject
{
    public IRelayCommand Increment => field ??= new RelayCommand(() => Count++);

    [ObservableProperty]
    public partial int Count { get; private set; }
}