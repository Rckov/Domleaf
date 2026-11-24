using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class InputModel : ObservableObject
{
    [ObservableProperty]
    public partial string Title { get; set; } = "Domleaf.Studio";
}