using Domleaf.Binding;
using Domleaf.Dom;
using Domleaf.Clipboard;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal partial class CodePane(IClipboard clipboard) : ObservableObject
{
    private string _copyLabelKey = "Copy";

    public Action<DomEvent> ScrollCode { get; } = ReadingPane.ScrollCode;
    public string CopyLabel => Ui?[_copyLabelKey] ?? string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CopyLabel))]
    public partial UiText? Ui { get; set; }

    [ObservableProperty]
    public partial SourceFile? File { get; set; }

    partial void OnFileChanged(SourceFile? value)
    {
        SetCopyLabel("Copy");
    }

    [RelayCommand]
    private async Task CopyAsync()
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

        string label;
        try
        {
            await clipboard.SetTextAsync(file.Text);
            label = "Copied";
        }
        catch (OperationCanceledException)
        {
            return;
        }
        catch (DomleafException error) when (error.Code == DomleafErrorCode.PlatformFailure)
        {
            label = "ClipboardBusy";
        }

        if (ReferenceEquals(file, File))
        {
            SetCopyLabel(label);
        }
    }

    private void SetCopyLabel(string key)
    {
        SetProperty(ref _copyLabelKey, key, nameof(CopyLabel));
    }
}