using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class MoireModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public string Angle
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Angle)));
        }
    } = "6deg";
}
