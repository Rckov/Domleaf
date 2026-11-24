using System.Runtime.InteropServices;
using System.Windows.Forms;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class CodePaneViewModel : ObservableObject
{
    private string _copyLabelKey = "Copy";

    public CodePaneViewModel()
    {
        Copy = new RelayCommand(CopySource);
        CopyOnKey = HandleCopyKey;
    }

    public IRelayCommand Copy { get; }
    public Action<DomEvent> CopyOnKey { get; }
    public Action<DomEvent> ScrollCode { get; } = HandleScrollKey;
    public string CopyLabel => Ui?[_copyLabelKey] ?? string.Empty;

    public UiText? Ui
    {
        get;
        set
        {
            if (SetProperty(ref field, value))
            {
                OnPropertyChanged(nameof(CopyLabel));
            }
        }
    }

    public SourceFile? File
    {
        get;
        set
        {
            if (SetProperty(ref field, value))
            {
                SetCopyLabel("Copy");
            }
        }
    }

    private void CopySource()
    {
        if (File is not { } file)
        {
            return;
        }

        if (file.Text.Length == 0)
        {
            SetCopyLabel("EmptyFile");
            return;
        }

        try
        {
            Clipboard.SetText(file.Text);
            SetCopyLabel("Copied");
        }
        catch (ExternalException)
        {
            SetCopyLabel("ClipboardBusy");
        }
    }

    private void SetCopyLabel(string key) => SetProperty(ref _copyLabelKey, key, nameof(CopyLabel));

    private void HandleCopyKey(DomEvent e)
    {
        if (Keyboard.Activate(e))
        {
            Copy.Execute(null);
        }
    }

    private static void HandleScrollKey(DomEvent e)
    {
        if (e.CurrentTarget is not { } pane || !Keyboard.Unmodified(e))
        {
            return;
        }

        var (x, y) = pane.ScrollPosition;
        switch (e.Key)
        {
            case "ArrowLeft":
                x -= 40;
                break;
            case "ArrowRight":
                x += 40;
                break;
            case "ArrowUp":
                y -= 21;
                break;
            case "ArrowDown":
                y += 21;
                break;
            case "PageUp":
                y -= pane.Bounds.Height;
                break;
            case "PageDown":
                y += pane.Bounds.Height;
                break;
            default:
                return;
        }

        e.PreventDefault();
        pane.ScrollTo(Math.Max(0, x), Math.Max(0, y));
    }
}