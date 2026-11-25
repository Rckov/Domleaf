using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class CodePaneViewModel : ObservableObject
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

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CopyLabel))]
    public partial UiText? Ui { get; set; }

    [ObservableProperty]
    public partial SourceFile? File { get; set; }

    partial void OnFileChanged(SourceFile? value) => SetCopyLabel("Copy");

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

        SetCopyLabel(ClipboardText.TryCopy(file.Text) ? "Copied" : "ClipboardBusy");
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

        (double X, double Y)? delta = e.Key switch
        {
            "ArrowLeft" => (-40, 0),
            "ArrowRight" => (40, 0),
            "ArrowUp" => (0, -21),
            "ArrowDown" => (0, 21),
            "PageUp" => (0, -pane.Bounds.Height),
            "PageDown" => (0, pane.Bounds.Height),
            _ => null
        };
        if (delta is { } step)
        {
            e.PreventDefault();
            (double x, double y) = pane.ScrollPosition;
            pane.ScrollTo(Math.Max(0, x + step.X), Math.Max(0, y + step.Y));
        }
    }
}