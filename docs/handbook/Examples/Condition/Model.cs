using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class ConditionModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public bool Expanded
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Expanded)));
        }
    }
}
