using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class TabsModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public string Section
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Section)));
        }
    } = "view";
}
