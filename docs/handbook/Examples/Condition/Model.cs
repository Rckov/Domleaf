using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class ConditionModel : ObservableObject
{
    [ObservableProperty]
    public partial bool Expanded { get; set; }
}