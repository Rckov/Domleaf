using System.ComponentModel;
using Domleaf;

namespace StarterApp._1;

[BindableModel]
internal sealed class MainViewModel : INotifyPropertyChanged
{
    private string _name = "world";

    public event PropertyChangedEventHandler? PropertyChanged;

    public string Name
    {
        get => _name;
        set
        {
            if (_name == value)
            {
                return;
            }

            _name = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Name)));
        }
    }
}