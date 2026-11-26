using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal partial class FileManagerViewModel : ObservableObject
{
    private readonly SettingsViewModel _preferences;
    private readonly IFileManagerService _service;
    private FileInfoSnapshot? _deleteTarget;
    private (string Key, string Detail)? _error;

    internal FileManagerViewModel(SettingsViewModel preferences, IFileManagerService service)
    {
        _preferences = preferences;
        _service = service;
        preferences.PropertyChanged += OnPreferencesChanged;
    }

    internal event Action? FocusRequested;

    public UiText Ui => _preferences.Ui;

    public IAsyncRelayCommand ChooseRoot => field ??= FileCommand(ChooseRootAsync);
    public IAsyncRelayCommand OpenRoot => field ??= FileCommand(
        () => MoveAsync(FolderMove.Address, RootInput), () => !string.IsNullOrWhiteSpace(RootInput));
    public IAsyncRelayCommand Back => field ??= FileCommand(() => MoveAsync(FolderMove.Back), () => _history.Back.Count > 0);
    public IAsyncRelayCommand Forward => field ??= FileCommand(() => MoveAsync(FolderMove.Forward), () => _history.Forward.Count > 0);
    public IAsyncRelayCommand Up => field ??= FileCommand(
        () => MoveAsync(FolderMove.Open, Path.GetDirectoryName(CurrentPath)),
        () => _directory is { } directory && !SamePath(directory.Path, directory.Tree.Root));
    public IAsyncRelayCommand Refresh => field ??= FileCommand(() => MoveAsync(FolderMove.Refresh));
    public IAsyncRelayCommand<string> NavigateTo => field ??= FileCommand<string>(path => MoveAsync(FolderMove.Open, path));
    public IAsyncRelayCommand<FileEntry> OpenEntry => field ??= FileCommand<FileEntry>(OpenAsync);
    public IAsyncRelayCommand<FileTreeRow> ToggleFolder => field ??= new AsyncRelayCommand<FileTreeRow>(
        row => row is null ? Task.CompletedTask : TryFileOperationAsync(() => ToggleAsync(row)), _ => !IsLoading);
    public IAsyncRelayCommand<string> SortBy => field ??= new AsyncRelayCommand<string>(
        key => key is null ? Task.CompletedTask : SortAsync(key), AsyncRelayCommandOptions.AllowConcurrentExecutions);

    public IRelayCommand EditRoot => field ??= new RelayCommand(() => SetDialog(FileDialog.Path));
    public IRelayCommand NewFolder => field ??= new RelayCommand(() => SetDialog(FileDialog.NewFolder));
    public IRelayCommand NewFile => field ??= new RelayCommand(() => SetDialog(FileDialog.NewFile));
    public IRelayCommand Delete => field ??= new RelayCommand(
        () => SetDialog(FileDialog.Delete), () => Selected is { Info.Link: false });
    public IAsyncRelayCommand Confirm => field ??= new AsyncRelayCommand(() => TryFileOperationAsync(ConfirmAsync),
        () => ConfirmingDelete || EditingName && !string.IsNullOrWhiteSpace(DraftName));
    public IRelayCommand Cancel => field ??= new RelayCommand(() => SetDialog(FileDialog.None));

    public IRelayCommand ListView => field ??= new RelayCommand(() => ViewMode = "list");
    public IRelayCommand GridView => field ??= new RelayCommand(() => ViewMode = "grid");
    public IRelayCommand ToggleMenu => field ??= new RelayCommand(() => MenuOpen = !MenuOpen);
    public IRelayCommand ToggleTree => field ??= new RelayCommand(() => TreeOpen = !TreeOpen);

    [ObservableProperty]
    public partial string ViewMode { get; private set; } = "list";

    [ObservableProperty]
    public partial bool MenuOpen { get; private set; }

    [ObservableProperty]
    public partial bool TreeOpen { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(OpenRoot))]
    public partial string RootInput { get; set; } = "";

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(Confirm))]
    public partial string DraftName { get; set; } = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(EditingName), nameof(EditingRoot), nameof(ConfirmingDelete), nameof(Prompt))]
    [NotifyCanExecuteChangedFor(nameof(Confirm))]
    internal partial FileDialog DialogMode { get; private set; }

    public bool EditingName => DialogMode is FileDialog.NewFolder or FileDialog.NewFile;
    public bool EditingRoot => DialogMode == FileDialog.Path;
    public bool ConfirmingDelete => DialogMode == FileDialog.Delete;
    public bool HasRoot => _directory is not null;
    public string Error => _error is { } error ? string.Format(Ui.Culture, Ui[error.Key], error.Detail) : "";
    public string Prompt => DialogMode switch
    {
        FileDialog.NewFile => Ui["FileNewFile"],
        FileDialog.NewFolder => Ui["FileNewFolder"],
        FileDialog.Delete => string.Format(Ui.Culture, Ui["FileDeletePrompt"], _deleteTarget?.Name),
        _ => ""
    };

    private async Task ChooseRootAsync()
    {
        if (_service.ChooseFolder(Ui["FileChooseFolder"]) is { } path)
        {
            await MoveAsync(FolderMove.ChooseRoot, path);
        }
    }

    private async Task OpenAsync(FileEntry entry)
    {
        if (_directory is not { } directory || !EntryRows.Contains(entry))
        {
            return;
        }

        if (entry.IsDirectory)
        {
            await MoveAsync(FolderMove.Open, entry.Path, entry.Info);
        }
        else
        {
            _service.OpenFile(directory.Tree.Root, entry.Info);
        }
    }

    private void SetDialog(FileDialog mode, bool focusListing = false)
    {
        bool needsFocus = DialogMode != FileDialog.None || mode != FileDialog.None || focusListing;
        CancelRead();

        SetProperty(ref _error, null, nameof(Error));
        MenuOpen = false;
        DraftName = "";
        if (mode == FileDialog.Path)
        {
            RootInput = CurrentPath;
        }

        _deleteTarget = mode == FileDialog.Delete ? Selected?.Info : null;
        DialogMode = mode;
        if (needsFocus)
        {
            FocusRequested?.Invoke();
        }
    }

    private async Task ConfirmAsync()
    {
        if (_directory is not { } directory)
        {
            return;
        }
        string? created = null;
        if (EditingName)
        {
            created = _service.Create(directory.Tree.Root, directory.Path, DraftName, DialogMode == FileDialog.NewFolder);
        }
        else if (ConfirmingDelete && _deleteTarget is { } target)
        {
            _service.Recycle(directory.Tree.Root, target);
        }
        else
        {
            return;
        }

        SetDialog(FileDialog.None);
        await MoveAsync(FolderMove.Refresh, select: created);
    }

    private IAsyncRelayCommand FileCommand(Func<Task> action, Func<bool>? canExecute = null) =>
        new AsyncRelayCommand(() => TryFileOperationAsync(action), canExecute ?? (static () => true),
            AsyncRelayCommandOptions.AllowConcurrentExecutions);

    private IAsyncRelayCommand<T> FileCommand<T>(Func<T, Task> action) where T : class =>
        new AsyncRelayCommand<T>(value => value is null ? Task.CompletedTask : TryFileOperationAsync(() => action(value)),
            AsyncRelayCommandOptions.AllowConcurrentExecutions);

    private async Task TryFileOperationAsync(Func<Task> action)
    {
        SetProperty(ref _error, null, nameof(Error));
        try
        {
            await action();
        }
        catch (OperationCanceledException) { }
        catch (Exception error) when (FileProblem.GetMessageKey(error) is { } key)
        {
            SetProperty(ref _error, (key, error.Message), nameof(Error));
        }
    }

    private async void OnPreferencesChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(SettingsViewModel.Ui))
        {
            OnPropertyChanged(nameof(Ui));
            OnPropertyChanged(nameof(Prompt));
            OnPropertyChanged(nameof(Error));
            OnPropertyChanged(nameof(ItemCountText));
            OnPropertyChanged(nameof(SelectionText));
            await RefreshRowsAsync(refreshTree: true);
        }
    }
}

internal enum FileDialog
{
    None,
    Path,
    NewFile,
    NewFolder,
    Delete
}