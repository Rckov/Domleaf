using System.Collections.Immutable;
using System.Globalization;

namespace Domleaf.Handbook.Models;

internal record FolderTree(string Root)
{
    private record Branch(string[] Children, bool Expanded);

    private ImmutableDictionary<string, Branch> Branches { get; init; } =
        ImmutableDictionary.Create<string, Branch>(StringComparer.OrdinalIgnoreCase);

    internal bool HasChild(string parent, string child) =>
        Branches.TryGetValue(parent, out Branch? branch) && branch.Children.Contains(child, StringComparer.OrdinalIgnoreCase);

    internal bool IsExpanded(string path) =>
        Branches.TryGetValue(path, out Branch? branch) && branch.Expanded;

    internal FolderTree Expand(string path, string[] children) =>
        this with { Branches = Branches.SetItem(path, new Branch(children, true)) };

    internal FolderTree SetExpanded(string path, bool expanded) =>
        this with { Branches = Branches.SetItem(path, Branches[path] with { Expanded = expanded }) };

    internal FileCrumb[] Breadcrumbs(string current)
    {
        Stack<FileCrumb> result = new();
        for (DirectoryInfo? dir = new(current); dir is not null; dir = dir.Parent)
        {
            result.Push(new(dir.FullName, dir.Name, result.Count == 0));
            if (string.Equals(dir.FullName, Root, StringComparison.OrdinalIgnoreCase))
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
        pending.Push((Root, 0));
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