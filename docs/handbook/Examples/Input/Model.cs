using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class InputModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public string Title
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Title)));
        }
    } = "Domleaf.Studio";
}
