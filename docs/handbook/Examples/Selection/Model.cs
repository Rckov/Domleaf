using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class SelectionModel : ObservableObject
{
    public string[] Items { get; } = ["Разметка", "Модель", "Окно"];

    [ObservableProperty]
    public partial string Choice { get; set; } = "Разметка";
}