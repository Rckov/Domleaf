using System;
using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class DispatchModel(Application app) : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public string Draft { get; set; } = "build-042";
    public string Delivered { get; private set; } = "—";

    public Action Enqueue => () =>
    {
        string message = Draft;
        app.Dispatcher.Post(() =>
        {
            Delivered = message;
            PropertyChanged?.Invoke(this, new(nameof(Delivered)));
        });
    };
}
