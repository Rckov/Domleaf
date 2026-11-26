using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.ViewModels;

internal partial class FileManagerViewModel
{
    private readonly FolderHistory _history = new();
    private FolderListing? _directory;
    private CancellationTokenSource? _reading;

    private string CurrentPath => _directory?.Path ?? "";

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(Back), nameof(Forward), nameof(Up), nameof(ToggleFolder))]
    public partial bool IsLoading { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEmpty), nameof(ItemCountText))]
    public partial FileEntry[] EntryRows { get; private set; } = [];

    [ObservableProperty]
    public partial FileTreeRow[] TreeRows { get; private set; } = [];

    [ObservableProperty]
    public partial FileCrumb[] Breadcrumbs { get; private set; } = [];

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(SelectionText))]
    [NotifyCanExecuteChangedFor(nameof(Delete))]
    public partial FileEntry? Selected { get; set; }

    [ObservableProperty]
    public partial string SortColumn { get; private set; } = "name";

    [ObservableProperty]
    public partial bool Descending { get; private set; }

    [ObservableProperty]
    public partial bool AlternateListing { get; private set; }

    public bool IsEmpty => EntryRows.Length == 0;
    public string ItemCountText => string.Format(Ui.Culture, Ui[EntryRows.Length == 1 ? "FileItemOne" : "FileItemCount"], EntryRows.Length);
    public string SelectionText => Selected switch
    {
        null => "",
        { Info.Bytes: null } => Ui["FileSelectedOne"],
        { } entry => string.Format(Ui.Culture, Ui["FileSelectedSize"], entry.Size)
    };

    private void CancelRead()
    {
        _reading?.Cancel();
        _reading = null;
        IsLoading = false;
    }

    private Task MoveAsync(FolderMove move, string? path = null, FileInfoSnapshot? expected = null, string? select = null)
    {
        Stack<string>? history = _history.For(move);
        if (history is { Count: 0 } || _directory is null && move is not (FolderMove.ChooseRoot or FolderMove.Address))
        {
            return Task.CompletedTask;
        }

        return ReadAsync(async token =>
        {
            string destination = FilePath.Normalize(history?.Peek() ?? path ?? CurrentPath);
            FolderTree? previous = _directory?.Tree;
            bool newRoot = move == FolderMove.ChooseRoot || move == FolderMove.Address
                && (previous is null || !FilePath.Contains(previous.Root, destination));
            if (!newRoot && move is FolderMove.Open or FolderMove.Address && SamePath(CurrentPath, destination) && expected is null)
            {
                ShowLocation();
                return;
            }

            FolderListing listing = await ReadDestinationAsync(destination, newRoot ? null : previous, expected, history, token);
            var rows = await PrepareRowsAsync(listing, token);
            token.ThrowIfCancellationRequested();
            _history.Visit(move, CurrentPath, listing.Path, newRoot);
            if (!SamePath(CurrentPath, listing.Path))
            {
                AlternateListing = !AlternateListing;
            }

            bool firstFolder = _directory is null;
            _directory = listing;
            Breadcrumbs = listing.Tree.Breadcrumbs(listing.Path);
            TreeRows = rows.Tree;
            ApplyRows(rows.Files, select ?? (move == FolderMove.Refresh ? Selected?.Path : null));
            if (firstFolder)
            {
                OnPropertyChanged(nameof(HasRoot));
            }
            MenuOpen = false;
            if (move != FolderMove.Refresh)
            {
                ShowLocation(firstFolder);
            }
        });
    }

    private void ShowLocation(bool focusListing = false)
    {
        RootInput = CurrentPath;
        TreeOpen = false;
        SetDialog(FileDialog.None, focusListing);
    }

    private Task ToggleAsync(FileTreeRow row)
    {
        if (IsLoading || _directory is not { } directory || !row.CanExpand)
        {
            return Task.CompletedTask;
        }

        return ReadAsync(async token =>
        {
            CultureInfo culture = Ui.Culture;
            var (tree, rows) = await Task.Run(() =>
            {
                FolderTree tree = _service.ToggleFolder(directory.Tree, row.Path, token);
                return (tree, tree.Rows(directory.Path, culture));
            }, token);
            token.ThrowIfCancellationRequested();
            _directory = directory with { Tree = tree };
            TreeRows = culture.Equals(Ui.Culture) ? rows : tree.Rows(directory.Path, Ui.Culture);
        });
    }

    private async Task SortAsync(string column)
    {
        if (column is not ("name" or "type" or "size" or "modified"))
        {
            return;
        }

        Descending = SortColumn == column && !Descending;
        SortColumn = column;
        await RefreshRowsAsync();
    }

    private async Task<FolderListing> ReadDestinationAsync(
        string path, FolderTree? tree, FileInfoSnapshot? expected, Stack<string>? history, CancellationToken token)
    {
        while (true)
        {
            try
            {
                return await Task.Run(() => _service.ReadFolder(path, tree, expected, token), token);
            }
            catch (IOException error) when (!token.IsCancellationRequested && history is not null
                && error is DirectoryNotFoundException or FileNotFoundException)
            {
                history.Pop();
                if (!history.TryPeek(out string? next))
                {
                    throw;
                }

                path = next;
            }
        }
    }

    private async Task RefreshRowsAsync(bool refreshTree = false)
    {
        if (_directory is not { } directory)
        {
            return;
        }

        var rows = await PrepareRowsAsync(directory, CancellationToken.None, refreshTree ? null : TreeRows);
        if (ReferenceEquals(directory.Entries, _directory.Entries))
        {
            ApplyRows(rows.Files, Selected?.Path);
        }
        if (refreshTree && ReferenceEquals(directory.Tree, _directory.Tree))
        {
            TreeRows = rows.Tree;
        }
    }

    private async Task<(FileEntry[] Files, FileTreeRow[] Tree)> PrepareRowsAsync(
        FolderListing directory, CancellationToken token, FileTreeRow[]? existingTree = null)
    {
        while (true)
        {
            token.ThrowIfCancellationRequested();
            var order = (SortColumn, Descending, Ui);
            CultureInfo culture = Ui.Culture;
            var rows = await Task.Run(() => (
                FileEntry.Order(directory.Entries, order.Ui, order.SortColumn, order.Descending),
                existingTree ?? directory.Tree.Rows(directory.Path, culture)), token);
            if (order == (SortColumn, Descending, Ui))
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

    private async Task ReadAsync(Func<CancellationToken, Task> read)
    {
        _reading?.Cancel();
        using CancellationTokenSource request = new();
        _reading = request;
        IsLoading = true;
        try
        {
            await read(request.Token);
        }
        catch (Exception) when (request.IsCancellationRequested) { }
        finally
        {
            if (_reading == request)
            {
                _reading = null;
                IsLoading = false;
            }
        }
    }

    private static bool SamePath(string left, string right) => string.Equals(left, right, StringComparison.OrdinalIgnoreCase);
}