using System.Collections.Immutable;
using System.Globalization;

namespace Domleaf.Handbook;

internal sealed record FolderTree(FileWorkspace Workspace)
{
    private sealed record Branch(string[] Children, bool Expanded);

    private ImmutableDictionary<string, Branch> Branches { get; init; } =
        ImmutableDictionary.Create<string, Branch>(StringComparer.OrdinalIgnoreCase);

    internal FolderTree Visit(string path, FileInfoSnapshot[] entries, CancellationToken token)
    {
        token.ThrowIfCancellationRequested();
        ImmutableDictionary<string, Branch> branches = Branches;
        FileCrumb[] crumbs = Breadcrumbs(path);
        for (int i = 1; i < crumbs.Length; i++)
        {
            string parent = crumbs[i - 1].Path;
            string child = crumbs[i].Path;
            branches.TryGetValue(parent, out Branch? branch);
            string[]? children = branch?.Children;
            if (children is null || !children.Contains(child, StringComparer.OrdinalIgnoreCase))
            {
                children = Workspace.Folders(parent, token);
                if (!children.Contains(child, StringComparer.OrdinalIgnoreCase))
                {
                    throw new DirectoryNotFoundException(child);
                }
            }

            branches = branches.SetItem(parent, new Branch(children, true));
        }

        string[] folders = [.. entries.Where(entry => entry.Directory && !entry.Link).Select(entry => entry.Path)];
        return this with { Branches = branches.SetItem(path, new Branch(folders, true)) };
    }

    internal FolderTree Toggle(string path, CancellationToken token)
    {
        token.ThrowIfCancellationRequested();
        Branch next = Branches.TryGetValue(path, out Branch? branch) && branch.Expanded
            ? branch with { Expanded = false }
            : new Branch(Workspace.Folders(path, token), true);
        return this with { Branches = Branches.SetItem(path, next) };
    }

    internal FileCrumb[] Breadcrumbs(string current)
    {
        Stack<FileCrumb> result = new();
        for (DirectoryInfo? dir = new(current); dir is not null; dir = dir.Parent)
        {
            result.Push(new(dir.FullName, dir.Name, result.Count == 0));
            if (string.Equals(dir.FullName, Workspace.Root, StringComparison.OrdinalIgnoreCase))
            {
                break;
            }
        }

        return [.. result];
    }

    internal FileTreeRow[] Rows(string current, CultureInfo culture)
    {
        List<FileTreeRow> rows = [];
        Stack<(string Path, int Depth)> pending = new();
        pending.Push((Workspace.Root, 0));
        StringComparer comparer = StringComparer.Create(culture, ignoreCase: true);
        while (pending.TryPop(out (string Path, int Depth) item))
        {
            string name = Path.GetFileName(item.Path);
            Branches.TryGetValue(item.Path, out Branch? branch);
            bool canExpand = branch?.Children.Length != 0;
            bool expanded = canExpand && branch is { Expanded: true };
            rows.Add(new FileTreeRow(item.Path, string.IsNullOrEmpty(name) ? item.Path : name,
                (item.Depth * 18).ToString(CultureInfo.InvariantCulture) + "px", expanded, canExpand,
                string.Equals(item.Path, current, StringComparison.OrdinalIgnoreCase)));
            if (branch is { Expanded: true })
            {
                foreach (string child in branch.Children.OrderDescending(comparer))
                {
                    pending.Push((child, item.Depth + 1));
                }
            }
        }

        return [.. rows];
    }
}