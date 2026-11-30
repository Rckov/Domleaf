using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal partial class SelectionModel : ObservableObject
{
    public string[] Items { get; } = ["Разметка", "Модель", "Окно"];

    [ObservableProperty]
    public partial string Choice { get; set; } = "Разметка";
}