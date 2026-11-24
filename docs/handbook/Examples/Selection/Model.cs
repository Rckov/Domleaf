using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class SelectionModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public string[] Items { get; } = ["Разметка", "Модель", "Окно"];

    public string Choice
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Choice)));
        }
    } = "Разметка";
}
