using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal partial class CodePane(IClipboardService clipboard) : ObservableObject
{
    private string _copyLabelKey = "Copy";

    public IRelayCommand CopyCommand => field ??= new RelayCommand(CopySource);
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

        SetCopyLabel(clipboard.TryCopy(file.Text) ? "Copied" : "ClipboardBusy");
    }

    private void SetCopyLabel(string key) => SetProperty(ref _copyLabelKey, key, nameof(CopyLabel));
}