using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class MoireModel : ObservableObject
{
    [ObservableProperty]
    public partial string Angle { get; set; } = "6deg";
}