using System.ComponentModel;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Windows.Input;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class FileManagerViewModel : ObservableObject
{
    private readonly Stack<string> _back = new();
    private readonly Stack<string> _forward = new();
    private FileWorkspace? _workspace;
    private FolderTree? _tree;
    private string _current = "";
    private FileInfoSnapshot[] _entries = [];
    private FileInfoSnapshot? _deleteTarget;
    private FileEntry? _selected;
    private string _errorKey = "";
    private string _errorDetail = "";

    internal FileManagerViewModel(SettingsViewModel preferences)
    {
        Preferences = preferences;
        ChooseRoot = Command(() =>
        {
            if (FileShell.ChooseFolder(Ui["FileChooseFolder"]) is { } path)
            {
                SelectRoot(path);
            }
        });
        OpenRoot = Command(OpenAddress);
        EditRoot = Command(() => StartDialog("path"));
        Back = Command(() => MoveThroughHistory(_back, _forward));
        Forward = Command(() => MoveThroughHistory(_forward, _back));
        Up = Command(() =>
        {
            if (CanUp)
            {
                Navigate(Path.GetDirectoryName(_current)!);
            }
        });
        Refresh = Command(RefreshDirectory);
        NewFolder = Command(() => StartDialog("folder"));
        NewFile = Command(() => StartDialog("file"));
        Delete = Command(() => StartDialog("delete"));
        Confirm = Command(ConfirmDialog);
        Cancel = Command(CloseDialog);
        ListView = Command(() => ViewMode = "list");
        GridView = Command(() => ViewMode = "grid");
        ToggleMenu = Command(() => MenuOpen = !MenuOpen);
        ToggleTree = Command(() => TreeOpen = !TreeOpen);
        SortBy = new RelayCommand<string>(key => Run(() => Sort(key)));
        NavigateCrumb = new RelayCommand<FileCrumb>(crumb =>
        {
            if (crumb is not null)
            {
                Run(() => Navigate(crumb.Path));
            }
        });
        NavigateFolder = new RelayCommand<FileTreeRow>(row =>
        {
            if (row is not null)
            {
                Run(() => Navigate(row.Path));
            }
        });
        ToggleFolder = new RelayCommand<FileTreeRow>(row =>
        {
            if (row is { CanExpand: true } && _tree is not null)
            {
                Run(() =>
                {
                    _tree.Toggle(row.Path);
                    TreeRows = _tree.Rows(_current, Culture);
                });
            }
        });
        OpenEntry = new RelayCommand<FileEntry>(entry => Run(() => Open(entry)));
        preferences.PropertyChanged += OnPreferencesChanged;
    }

    internal event Action<string>? FocusRequested;

    public SettingsViewModel Preferences { get; }
    public IRelayCommand ChooseRoot { get; }
    public IRelayCommand OpenRoot { get; }
    public IRelayCommand EditRoot { get; }
    public IRelayCommand Back { get; }
    public IRelayCommand Forward { get; }
    public IRelayCommand Up { get; }
    public IRelayCommand Refresh { get; }
    public IRelayCommand NewFolder { get; }
    public IRelayCommand NewFile { get; }
    public IRelayCommand Delete { get; }
    public IRelayCommand Confirm { get; }
    public IRelayCommand Cancel { get; }
    public IRelayCommand ListView { get; }
    public IRelayCommand GridView { get; }
    public IRelayCommand ToggleMenu { get; }
    public IRelayCommand ToggleTree { get; }
    public IRelayCommand<string> SortBy { get; }
    public IRelayCommand<FileCrumb> NavigateCrumb { get; }
    public IRelayCommand<FileTreeRow> NavigateFolder { get; }
    public IRelayCommand<FileTreeRow> ToggleFolder { get; }
    public IRelayCommand<FileEntry> OpenEntry { get; }
    public Action<DomEvent> ActivateButton => e => Activate(e, e.Parameter as ICommand);
    public Action<DomEvent> FolderKey => e => Activate(e, NavigateFolder, e.Parameter);
    public Action<DomEvent> ToggleKey => e => Activate(e, ToggleFolder, e.Parameter);
    public Action<DomEvent> CrumbKey => e => Activate(e, NavigateCrumb, e.Parameter);
    public Action<DomEvent> SortKey => e => Activate(e, SortBy, e.Parameter);
    public Action<DomEvent> EntryKey => HandleEntryKey;
    public Action<DomEvent> RootKey => e => HandleInputKey(e, OpenRoot);
    public Action<DomEvent> DraftKey => e => HandleInputKey(e, Confirm);

    public bool HasRoot => _workspace is not null;
    public bool CanBack => _back.Count != 0;
    public bool CanForward => _forward.Count != 0;
    public bool CanUp => HasRoot && !SamePath(_current, _workspace!.Root);
    public bool CanDelete => Selected is not null && !Selected.Info.Link;
    public bool HasSelection => Selected is not null;
    public bool IsEmpty => HasRoot && EntryRows.Length == 0;
    public bool EditingName => DialogMode is "folder" or "file";
    public bool EditingRoot => DialogMode == "path";
    public bool ConfirmingDelete => DialogMode == "delete";
    public bool CanConfirm => EditingRoot ? !string.IsNullOrWhiteSpace(RootInput)
        : ConfirmingDelete || EditingName && !string.IsNullOrWhiteSpace(DraftName);
    public bool AlternateListing { get; private set; }
    public bool MenuOpen { get; private set; }
    public bool TreeOpen { get; private set; }
    public string DialogMode { get; private set; } = "";
    public string SortColumn { get; private set; } = "name";
    public bool Descending { get; private set; }
    public FileEntry[] EntryRows { get; private set; } = [];
    public FileTreeRow[] TreeRows { get; private set; } = [];
    public FileCrumb[] Breadcrumbs { get; private set; } = [];

    public FileEntry? Selected
    {
        get => _selected;
        set
        {
            if (SetProperty(ref _selected, value))
            {
                OnPropertyChanged(nameof(SelectedName));
                OnPropertyChanged(nameof(SelectionText));
                OnPropertyChanged(nameof(CanDelete));
                OnPropertyChanged(nameof(HasSelection));
            }
        }
    }

    public string RootInput
    {
        get;
        set
        {
            if (SetProperty(ref field, value))
            {
                OnPropertyChanged(nameof(CanConfirm));
            }
        }
    } = "";

    public string DraftName
    {
        get;
        set
        {
            if (SetProperty(ref field, value))
            {
                OnPropertyChanged(nameof(CanConfirm));
            }
        }
    } = "";

    public string ViewMode
    {
        get;
        set
        {
            if (value is "list" or "grid")
            {
                SetProperty(ref field, value);
            }
        }
    } = "list";

    public string Prompt => DialogMode switch
    {
        "file" => Ui["FileNewFile"],
        "folder" => Ui["FileNewFolder"],
        "delete" => string.Format(Culture, Ui["FileDeletePrompt"], _deleteTarget?.Name),
        "path" => Ui["FileOpenPath"],
        _ => ""
    };

    public string Error => _errorKey.Length == 0 ? "" : string.Format(Culture, Ui[_errorKey], _errorDetail);
    public string ItemCountText => string.Format(Culture, Ui[EntryRows.Length == 1 ? "FileItemOne" : "FileItemCount"], EntryRows.Length);
    public string SelectedName => Selected?.Name ?? "";
    public string SelectionText => Selected is null ? "" : Selected.Info.Bytes is null
        ? Ui["FileSelectedOne"] : string.Format(Culture, Ui["FileSelectedSize"], Selected.Size);

    private UiText Ui => Preferences.Ui;
    private CultureInfo Culture => CultureInfo.GetCultureInfo(Preferences.Language);
    private IRelayCommand Command(Action action) => new RelayCommand(() => Run(action));
    private static bool SamePath(string left, string right) => string.Equals(left, right, StringComparison.OrdinalIgnoreCase);

    private void SelectRoot(string path)
    {
        FileWorkspace workspace = new(path);
        FileInfoSnapshot[] entries = workspace.Read(workspace.Root);
        _workspace = workspace;
        _tree = new FolderTree(workspace);
        _tree.Visit(workspace.Root, entries);
        _back.Clear();
        _forward.Clear();
        RootInput = workspace.Root;
        SetDirectory(workspace.Root, entries);
    }

    private void OpenAddress()
    {
        string path = FileWorkspace.NormalizePath(RootInput);
        if (_workspace?.Contains(path) == true)
        {
            Navigate(path);
            CloseDialog();
        }
        else
        {
            SelectRoot(path);
        }
    }

    private FileInfoSnapshot[] ReadDirectory(string path)
    {
        FileInfoSnapshot[] entries = _workspace!.Read(path);
        _tree!.Visit(path, entries);
        return entries;
    }

    private void Navigate(string path)
    {
        if (_workspace is null || SamePath(_current, path))
        {
            return;
        }

        FileInfoSnapshot[] entries = ReadDirectory(path);
        _back.Push(_current);
        _forward.Clear();
        SetDirectory(path, entries);
    }

    private void MoveThroughHistory(Stack<string> from, Stack<string> to)
    {
        if (_workspace is null)
        {
            return;
        }

        while (from.TryPeek(out string? path))
        {
            FileInfoSnapshot[] entries;
            try
            {
                entries = ReadDirectory(path);
            }
            catch (Exception error) when (error is DirectoryNotFoundException or FileNotFoundException)
            {
                from.Pop();
                if (from.Count == 0)
                {
                    throw;
                }
                continue;
            }

            from.Pop();
            to.Push(_current);
            SetDirectory(path, entries);
            return;
        }
    }

    private void SetDirectory(string path, FileInfoSnapshot[] entries)
    {
        if (!SamePath(_current, path))
        {
            AlternateListing = !AlternateListing;
        }

        _current = path;
        _entries = entries;
        TreeRows = _tree!.Rows(path, Culture);
        Breadcrumbs = _tree.Breadcrumbs(path);
        UpdateRows(null);
        CloseDialog();
        TreeOpen = false;
    }

    private void RefreshDirectory()
    {
        if (_workspace is not null)
        {
            string? selection = Selected?.Path;
            _entries = _workspace.Read(_current);
            _tree!.Visit(_current, _entries);
            TreeRows = _tree.Rows(_current, Culture);
            UpdateRows(selection);
            MenuOpen = false;
        }
    }

    private void Open(FileEntry? entry)
    {
        if (entry is null || _workspace is null || !EntryRows.Contains(entry))
        {
            return;
        }

        _workspace.CheckEntry(entry.Info);
        if (entry.IsDirectory)
        {
            Navigate(entry.Path);
        }
        else
        {
            FileShell.OpenFile(entry.Path);
        }
    }

    private void Sort(string? key)
    {
        if (key is not ("name" or "type" or "size" or "modified"))
        {
            return;
        }

        Descending = SortColumn == key && !Descending;
        SortColumn = key;
        UpdateRows(Selected?.Path);
    }

    private void UpdateRows(string? selectedPath)
    {
        CultureInfo culture = Culture;
        StringComparer comparer = StringComparer.Create(culture, ignoreCase: true);
        IEnumerable<FileEntry> rows = _entries.Select(info => new FileEntry(info, Ui, culture));
        IOrderedEnumerable<FileEntry> ordered = rows.OrderByDescending(entry => entry.IsDirectory);
        ordered = (SortColumn, Descending) switch
        {
            ("type", true) => ordered.ThenByDescending(entry => entry.Type, comparer),
            ("type", false) => ordered.ThenBy(entry => entry.Type, comparer),
            ("size", true) => ordered.ThenByDescending(entry => entry.Info.Bytes),
            ("size", false) => ordered.ThenBy(entry => entry.Info.Bytes),
            ("modified", true) => ordered.ThenByDescending(entry => entry.Info.ModifiedUtc),
            ("modified", false) => ordered.ThenBy(entry => entry.Info.ModifiedUtc),
            ("name", true) => ordered.ThenByDescending(entry => entry.Name, comparer),
            _ => ordered
        };
        EntryRows = [.. ordered.ThenBy(entry => entry.Name, comparer)];
        _selected = selectedPath is null ? null : Array.Find(EntryRows, entry => SamePath(entry.Path, selectedPath));
    }

    private void StartDialog(string mode)
    {
        if (mode == "delete" && !CanDelete || mode is "folder" or "file" && !HasRoot)
        {
            return;
        }

        MenuOpen = false;
        DraftName = "";
        if (mode == "path")
        {
            RootInput = _current;
        }
        _deleteTarget = mode == "delete" ? Selected?.Info : null;
        DialogMode = mode;
    }

    private void CloseDialog()
    {
        DialogMode = "";
        DraftName = "";
        _deleteTarget = null;
        MenuOpen = false;
    }

    private void ConfirmDialog()
    {
        if (EditingRoot)
        {
            OpenAddress();
        }
        else if (_workspace is not null && EditingName)
        {
            string created = _workspace.Create(_current, DraftName, DialogMode == "folder");
            CloseDialog();
            RefreshDirectory();
            Selected = Array.Find(EntryRows, entry => SamePath(entry.Path, created));
        }
        else if (_workspace is not null && ConfirmingDelete && _deleteTarget is { } target)
        {
            _workspace.CheckEntry(target);
            FileShell.Recycle(target.Path);
            CloseDialog();
            RefreshDirectory();
        }
    }

    private void Run(Action action)
    {
        string previousDialog = DialogMode;
        bool hadRoot = HasRoot;
        _errorKey = "";
        _errorDetail = "";
        try
        {
            action();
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
        }
        OnPropertyChanged(string.Empty);
        if (DialogMode != previousDialog || !hadRoot && HasRoot)
        {
            string? selector = DialogMode switch
            {
                "file" or "folder" => "#file-manager-name",
                "path" => "#file-manager-path",
                "delete" => "#file-manager-cancel",
                _ when HasRoot => "#file-manager-entries",
                _ => null
            };
            if (selector is not null)
            {
                FocusRequested?.Invoke(selector);
            }
        }
    }

    private void OnPreferencesChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(Preferences.Ui))
        {
            UpdateRows(Selected?.Path);
            if (_tree is not null)
            {
                TreeRows = _tree.Rows(_current, Culture);
            }
            OnPropertyChanged(string.Empty);
        }
    }

    private static void Activate(DomEvent e, ICommand? command, object? value = null)
    {
        if (command is not null && !e.IsComposing && Keyboard.Activate(e) && command.CanExecute(value))
        {
            command.Execute(value);
        }
    }

    private void HandleEntryKey(DomEvent e)
    {
        if (e.Key == "Enter")
        {
            Activate(e, OpenEntry, e.Parameter as FileEntry ?? Selected);
        }
    }

    private void HandleInputKey(DomEvent e, ICommand confirm)
    {
        if (e.IsComposing || e.Repeat || !Keyboard.Unmodified(e))
        {
            return;
        }
        if (e.Key == "Enter")
        {
            e.PreventDefault();
            confirm.Execute(null);
        }
        else if (e.Key == "Escape" && DialogMode.Length > 0)
        {
            e.PreventDefault();
            Cancel.Execute(null);
        }
    }
}