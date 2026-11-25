using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

internal enum FolderMove
{
    Open,
    ChooseRoot,
    Back,
    Forward,
    Refresh
}

[BindableModel]
internal sealed partial class FileListViewModel(SettingsViewModel preferences) : ObservableObject
{
    private readonly Stack<string> _back = new();
    private readonly Stack<string> _forward = new();
    private FolderTree? _tree;
    private FileInfoSnapshot[] _entries = [];
    private CancellationTokenSource? _reading;

    internal FileWorkspace? Workspace => _tree?.Workspace;
    internal string CurrentPath { get; private set; } = "";
    internal bool CanGoBack => _back.Count > 0;
    internal bool CanGoForward => _forward.Count > 0;
    internal bool CanGoUp => Workspace is { } workspace && !SamePath(CurrentPath, workspace.Root);

    [ObservableProperty]
    public partial bool IsLoading { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEmpty), nameof(ItemCountText))]
    public partial FileEntry[] EntryRows { get; private set; } = [];

    [ObservableProperty]
    public partial FileTreeRow[] TreeRows { get; private set; } = [];

    [ObservableProperty]
    public partial FileCrumb[] Breadcrumbs { get; private set; } = [];

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasSelection), nameof(SelectedName), nameof(SelectionText))]
    public partial FileEntry? Selected { get; set; }

    [ObservableProperty]
    public partial string SortColumn { get; private set; } = "name";

    [ObservableProperty]
    public partial bool Descending { get; private set; }

    [ObservableProperty]
    public partial bool AlternateListing { get; private set; }

    public bool IsEmpty => EntryRows.Length == 0;
    public bool HasSelection => Selected is not null;
    public string SelectedName => Selected?.Name ?? "";
    public string ItemCountText => string.Format(Culture, preferences.Ui[EntryRows.Length == 1 ? "FileItemOne" : "FileItemCount"], EntryRows.Length);
    public string SelectionText => Selected is not { } selected ? "" : selected.Info.Bytes is null
        ? preferences.Ui["FileSelectedOne"] : string.Format(Culture, preferences.Ui["FileSelectedSize"], selected.Size);

    internal void CancelRead()
    {
        _reading?.Cancel();
        _reading = null;
        IsLoading = false;
    }

    internal async Task<bool> MoveAsync(FolderMove move, string? path = null, FileInfoSnapshot? expected = null, string? select = null)
    {
        Stack<string>? history = move switch { FolderMove.Back => _back, FolderMove.Forward => _forward, _ => null };
        if (history is { Count: 0 } || move == FolderMove.Refresh && _tree is null)
        {
            return false;
        }

        using CancellationTokenSource request = BeginRead();
        CancellationToken token = request.Token;
        try
        {
            string destination = FileWorkspace.NormalizePath(history?.Peek() ?? path ?? CurrentPath);
            FolderTree? previous = _tree;
            bool newRoot = move == FolderMove.ChooseRoot || previous is null || !previous.Workspace.Contains(destination);
            if (!newRoot && move == FolderMove.Open && SamePath(CurrentPath, destination) && expected is null)
            {
                return true;
            }

            (FolderTree Tree, FileInfoSnapshot[] Entries) listing;
            while (true)
            {
                try
                {
                    listing = await Task.Run(() => ReadFolder(destination, newRoot ? null : previous, expected, token), token);
                    break;
                }
                catch (IOException error) when (!token.IsCancellationRequested && history is not null
                    && error is DirectoryNotFoundException or FileNotFoundException)
                {
                    history.Pop();
                    if (!history.TryPeek(out string? next))
                    {
                        throw;
                    }
                    destination = next;
                }
            }

            var rows = await PrepareRowsAsync(listing.Entries, listing.Tree, destination, token);
            token.ThrowIfCancellationRequested();
            RecordMove(move, destination, newRoot);
            if (!SamePath(CurrentPath, destination))
            {
                AlternateListing = !AlternateListing;
            }
            CurrentPath = destination;
            _tree = listing.Tree;
            _entries = listing.Entries;
            Breadcrumbs = listing.Tree.Breadcrumbs(destination);
            TreeRows = rows.Tree;
            ApplyRows(rows.Files, select ?? (move == FolderMove.Refresh ? Selected?.Path : null));
            return true;
        }
        catch (Exception) when (token.IsCancellationRequested)
        {
            return false;
        }
        finally
        {
            EndRead(request);
        }
    }

    internal async Task ToggleAsync(FileTreeRow row)
    {
        if (IsLoading || _tree is not { } tree || !row.CanExpand)
        {
            return;
        }

        using CancellationTokenSource request = BeginRead();
        try
        {
            CultureInfo culture = Culture;
            string path = CurrentPath;
            var (next, rows) = await Task.Run(() =>
            {
                FolderTree next = tree.Toggle(row.Path, request.Token);
                return (next, next.Rows(path, culture));
            }, request.Token);
            request.Token.ThrowIfCancellationRequested();
            _tree = next;
            TreeRows = culture.Equals(Culture) ? rows : next.Rows(path, Culture);
        }
        catch (Exception) when (request.IsCancellationRequested) { }
        finally
        {
            EndRead(request);
        }
    }

    internal async Task SortAsync(string column)
    {
        if (column is not ("name" or "type" or "size" or "modified"))
        {
            return;
        }

        Descending = SortColumn == column && !Descending;
        SortColumn = column;
        await RefreshRowsAsync();
    }

    internal Task RefreshLanguageAsync()
    {
        OnPropertyChanged(nameof(ItemCountText));
        OnPropertyChanged(nameof(SelectionText));
        return RefreshRowsAsync();
    }

    private async Task RefreshRowsAsync()
    {
        if (_tree is not { } tree)
        {
            return;
        }

        FileInfoSnapshot[] entries = _entries;
        var rows = await PrepareRowsAsync(entries, tree, CurrentPath, CancellationToken.None);
        if (ReferenceEquals(entries, _entries))
        {
            ApplyRows(rows.Files, Selected?.Path);
        }
        if (ReferenceEquals(tree, _tree))
        {
            TreeRows = rows.Tree;
        }
    }

    private CultureInfo Culture => CultureInfo.GetCultureInfo(preferences.Language);

    private async Task<(FileEntry[] Files, FileTreeRow[] Tree)> PrepareRowsAsync(
        FileInfoSnapshot[] entries, FolderTree tree, string path, CancellationToken token)
    {
        while (true)
        {
            token.ThrowIfCancellationRequested();
            var order = (SortColumn, Descending, preferences.Ui);
            CultureInfo culture = Culture;
            var rows = await Task.Run(() => (
                FileEntry.Order(entries, order.Ui, culture, order.SortColumn, order.Descending),
                tree.Rows(path, culture)), token);
            if (order == (SortColumn, Descending, preferences.Ui))
            {
                return rows;
            }
        }
    }

    private void ApplyRows(FileEntry[] rows, string? select)
    {
        EntryRows = rows;
        Selected = select is null ? null : Array.Find(rows, entry => SamePath(entry.Path, select));
    }

    private static (FolderTree, FileInfoSnapshot[]) ReadFolder(
        string path, FolderTree? tree, FileInfoSnapshot? expected, CancellationToken token)
    {
        tree ??= new FolderTree(new FileWorkspace(path));
        if (expected is not null)
        {
            tree.Workspace.CheckEntry(expected);
        }

        FileInfoSnapshot[] entries = tree.Workspace.Read(path, token);
        return (tree.Visit(path, entries, token), entries);
    }

    private void RecordMove(FolderMove move, string destination, bool newRoot)
    {
        if (newRoot)
        {
            _back.Clear();
            _forward.Clear();
        }
        else if (move == FolderMove.Back)
        {
            _back.Pop();
            _forward.Push(CurrentPath);
        }
        else if (move == FolderMove.Forward)
        {
            _forward.Pop();
            _back.Push(CurrentPath);
        }
        else if (move == FolderMove.Open && !SamePath(CurrentPath, destination))
        {
            _back.Push(CurrentPath);
            _forward.Clear();
        }
    }

    private CancellationTokenSource BeginRead()
    {
        _reading?.Cancel();
        _reading = new CancellationTokenSource();
        IsLoading = true;
        return _reading;
    }

    private void EndRead(CancellationTokenSource request)
    {
        if (_reading == request)
        {
            _reading = null;
            IsLoading = false;
        }
    }

    private static bool SamePath(string left, string right) => string.Equals(left, right, StringComparison.OrdinalIgnoreCase);
}