using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class CodePresenter : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;
    public UiText? Ui { get; set; }

    public SourceFile? File
    {
        get;
        set
        {
            if (ReferenceEquals(field, value)) return;
            field = value;
            Status = "";
            PropertyChanged?.Invoke(this, new(nameof(File)));
        }
    }

    public string Status
    {
        get;
        private set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Status)));
        }
    } = "";

    public Action<DomEvent> CopyOnKey => e =>
    {
        if (Keyboard.Activate(e)) Copy();
    };

    public Action<DomEvent> ScrollCode => e =>
    {
        if (e.CurrentTarget is not { } pane || !Keyboard.Unmodified(e)) return;
        var (x, y) = pane.ScrollPosition;
        switch (e.Key)
        {
            case "ArrowLeft": x -= 40; break;
            case "ArrowRight": x += 40; break;
            case "ArrowUp": y -= 21; break;
            case "ArrowDown": y += 21; break;
            case "PageUp": y -= pane.Bounds.Height; break;
            case "PageDown": y += pane.Bounds.Height; break;
            default: return;
        }
        e.PreventDefault();
        pane.ScrollTo(Math.Max(0, x), Math.Max(0, y));
    };

    public Action Copy => () =>
    {
        if (File is null) return;
        if (File.Text.Length == 0)
        {
            Status = "empty";
            return;
        }
        try
        {
            Clipboard.SetText(File.Text);
            Status = "copied";
        }
        catch (ExternalException)
        {
            Status = "busy";
        }
    };
}
