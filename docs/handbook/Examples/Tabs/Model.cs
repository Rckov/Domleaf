using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class TabsModel : ObservableObject
{
    [ObservableProperty]
    public partial string Section { get; set; } = "view";
}