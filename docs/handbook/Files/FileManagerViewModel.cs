using System.ComponentModel;
using System.Globalization;
using System.Runtime.InteropServices;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class FileManagerViewModel : ObservableObject
{
    private FileInfoSnapshot? _deleteTarget;
    private string? _errorKey;
    private string _errorDetail = "";

    internal FileManagerViewModel(SettingsViewModel preferences)
    {
        Preferences = preferences;
        Listing = new FileListViewModel(preferences);
        ChooseRoot = FileCommand(async () =>
        {
            if (FileShell.ChooseFolder(Ui["FileChooseFolder"]) is { } path)
            {
                await MoveAsync(FolderMove.ChooseRoot, path);
            }
        });
        OpenRoot = FileCommand(() => MoveAsync(FolderMove.Open, RootInput), () => !string.IsNullOrWhiteSpace(RootInput));
        Back = FileCommand(() => MoveAsync(FolderMove.Back), () => Listing.CanGoBack);
        Forward = FileCommand(() => MoveAsync(FolderMove.Forward), () => Listing.CanGoForward);
        Up = FileCommand(() => MoveAsync(FolderMove.Open, Path.GetDirectoryName(Listing.CurrentPath)), () => Listing.CanGoUp);
        Refresh = FileCommand(() => MoveAsync(FolderMove.Refresh));
        NavigateTo = new AsyncRelayCommand<string>(path => path is null ? Task.CompletedTask
            : TryFileOperationAsync(() => MoveAsync(FolderMove.Open, path)), AsyncRelayCommandOptions.AllowConcurrentExecutions);
        OpenEntry = new AsyncRelayCommand<FileEntry>(entry => TryFileOperationAsync(() => OpenAsync(entry)),
            AsyncRelayCommandOptions.AllowConcurrentExecutions);
        ToggleFolder = new AsyncRelayCommand<FileTreeRow>(row => row is null ? Task.CompletedTask
            : TryFileOperationAsync(() => Listing.ToggleAsync(row)), _ => !Listing.IsLoading);
        SortBy = new AsyncRelayCommand<string>(key => key is null ? Task.CompletedTask : Listing.SortAsync(key),
            AsyncRelayCommandOptions.AllowConcurrentExecutions);
        EditRoot = new RelayCommand(() => StartDialog("path"));
        NewFolder = new RelayCommand(() => StartDialog("folder"));
        NewFile = new RelayCommand(() => StartDialog("file"));
        Delete = new RelayCommand(() => StartDialog("delete"), () => Listing.Selected is { Info.Link: false });
        Confirm = new AsyncRelayCommand(() => TryFileOperationAsync(ConfirmAsync),
            () => ConfirmingDelete || EditingName && !string.IsNullOrWhiteSpace(DraftName));
        Cancel = new RelayCommand(() =>
        {
            Listing.CancelRead();
            ClearError();
            CloseDialog();
        });
        Listing.PropertyChanged += OnListingChanged;
        preferences.PropertyChanged += OnPreferencesChanged;
    }

    internal event Action? FocusRequested;

    public SettingsViewModel Preferences { get; }
    public FileListViewModel Listing { get; }
    public IAsyncRelayCommand ChooseRoot { get; }
    public IAsyncRelayCommand OpenRoot { get; }
    public IAsyncRelayCommand Back { get; }
    public IAsyncRelayCommand Forward { get; }
    public IAsyncRelayCommand Up { get; }
    public IAsyncRelayCommand Refresh { get; }
    public IAsyncRelayCommand<string> NavigateTo { get; }
    public IAsyncRelayCommand<FileEntry> OpenEntry { get; }
    public IAsyncRelayCommand<FileTreeRow> ToggleFolder { get; }
    public IAsyncRelayCommand<string> SortBy { get; }
    public IRelayCommand EditRoot { get; }
    public IRelayCommand NewFolder { get; }
    public IRelayCommand NewFile { get; }
    public IRelayCommand Delete { get; }
    public IAsyncRelayCommand Confirm { get; }
    public IRelayCommand Cancel { get; }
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
    internal partial string DialogMode { get; private set; } = "";

    public bool EditingName => DialogMode is "folder" or "file";
    public bool EditingRoot => DialogMode == "path";
    public bool ConfirmingDelete => DialogMode == "delete";
    public bool HasRoot => Listing.Workspace is not null;
    public string Error => _errorKey is null ? "" : string.Format(Culture, Ui[_errorKey], _errorDetail);
    public string Prompt => DialogMode switch
    {
        "file" => Ui["FileNewFile"],
        "folder" => Ui["FileNewFolder"],
        "delete" => string.Format(Culture, Ui["FileDeletePrompt"], _deleteTarget?.Name),
        _ => ""
    };

    private UiText Ui => Preferences.Ui;
    private CultureInfo Culture => CultureInfo.GetCultureInfo(Preferences.Language);

    private async Task MoveAsync(FolderMove move, string? path = null, FileInfoSnapshot? expected = null, string? select = null)
    {
        bool hadRoot = HasRoot;
        if (!await Listing.MoveAsync(move, path, expected, select))
        {
            return;
        }

        if (!hadRoot)
        {
            OnPropertyChanged(nameof(HasRoot));
        }
        if (move != FolderMove.Refresh)
        {
            TreeOpen = false;
            RootInput = Listing.CurrentPath;
            CloseDialog(focusListing: !hadRoot);
        }
        MenuOpen = false;
    }

    private async Task OpenAsync(FileEntry? entry)
    {
        if (entry is null || Listing.Workspace is not { } workspace || !Listing.EntryRows.Contains(entry))
        {
            return;
        }

        if (entry.IsDirectory)
        {
            await MoveAsync(FolderMove.Open, entry.Path, entry.Info);
        }
        else
        {
            workspace.CheckEntry(entry.Info);
            FileShell.OpenFile(entry.Path);
        }
    }

    private void StartDialog(string mode)
    {
        Listing.CancelRead();
        ClearError();
        MenuOpen = false;
        DraftName = "";
        if (mode == "path")
        {
            RootInput = Listing.CurrentPath;
        }
        _deleteTarget = mode == "delete" ? Listing.Selected?.Info : null;
        DialogMode = mode;
        FocusRequested?.Invoke();
    }

    private void CloseDialog(bool focusListing = false)
    {
        bool hadDialog = DialogMode.Length != 0;
        DialogMode = "";
        DraftName = "";
        _deleteTarget = null;
        MenuOpen = false;
        if (hadDialog || focusListing)
        {
            FocusRequested?.Invoke();
        }
    }

    private async Task ConfirmAsync()
    {
        if (Listing.Workspace is not { } workspace)
        {
            return;
        }
        string? created = null;
        if (EditingName)
        {
            created = workspace.Create(Listing.CurrentPath, DraftName, DialogMode == "folder");
        }
        else if (ConfirmingDelete && _deleteTarget is { } target)
        {
            workspace.CheckEntry(target);
            FileShell.Recycle(target.Path);
        }
        else
        {
            return;
        }

        CloseDialog();
        await MoveAsync(FolderMove.Refresh, select: created);
    }

    private IAsyncRelayCommand FileCommand(Func<Task> action, Func<bool>? canExecute = null) =>
        new AsyncRelayCommand(() => TryFileOperationAsync(action), canExecute ?? (() => true),
            AsyncRelayCommandOptions.AllowConcurrentExecutions);

    private async Task TryFileOperationAsync(Func<Task> action)
    {
        ClearError();
        try
        {
            await action();
        }
        catch (OperationCanceledException) { }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException or Win32Exception or COMException)
        {
            int code = error is Win32Exception native ? native.NativeErrorCode : error.HResult & 0xffff;
            _errorKey = error switch
            {
                FileProblem problem => problem.Key,
                FileNotFoundException or DirectoryNotFoundException => "FileErrorMissing",
                UnauthorizedAccessException => "FileErrorAccess",
                ArgumentException or NotSupportedException => "FileErrorPath",
                _ when code is 80 or 183 => "FileErrorExists",
                _ when code == 5 => "FileErrorAccess",
                _ => "FileErrorSystem"
            };
            _errorDetail = error.Message;
            OnPropertyChanged(nameof(Error));
        }
    }

    private void ClearError()
    {
        if (_errorKey is not null)
        {
            _errorKey = null;
            _errorDetail = "";
            OnPropertyChanged(nameof(Error));
        }
    }

    private void OnListingChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(Listing.Selected):
                Delete.NotifyCanExecuteChanged();
                break;
            case nameof(Listing.IsLoading):
                ToggleFolder.NotifyCanExecuteChanged();
                Back.NotifyCanExecuteChanged();
                Forward.NotifyCanExecuteChanged();
                Up.NotifyCanExecuteChanged();
                break;
        }
    }

    private async void OnPreferencesChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(Preferences.Ui))
        {
            OnPropertyChanged(nameof(Prompt));
            OnPropertyChanged(nameof(Error));
            await Listing.RefreshLanguageAsync();
        }
    }
}