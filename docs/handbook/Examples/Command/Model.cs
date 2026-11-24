using System;
using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class CommandModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public int Count { get; private set; }

    public Action Increment => () =>
    {
        Count++;
        PropertyChanged?.Invoke(this, new(nameof(Count)));
    };
}
