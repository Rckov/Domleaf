using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class ConditionModel : ObservableObject
{
    [ObservableProperty]
    public partial bool Expanded { get; set; }
}