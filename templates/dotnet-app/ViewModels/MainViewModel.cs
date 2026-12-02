using System.ComponentModel;
using Domleaf.Binding;

namespace StarterApp._1;

[BindableModel]
internal sealed class MainViewModel : INotifyPropertyChanged
{
    public MainViewModel()
    {
        Increment = () =>
        {
            Count++;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Count)));
        };
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public int Count { get; private set; }

    public Action Increment { get; }
}