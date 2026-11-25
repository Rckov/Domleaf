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
    }

    public IRelayCommand Copy { get; }
    public Action<DomEvent> ActivateButton { get; } = Keyboard.ActivateButton;
    public Action<DomEvent> ScrollCode { get; } = ReadingPane.ScrollCode;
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
}