using System.Globalization;

namespace Domleaf.Handbook;

internal sealed class FolderTree(FileWorkspace workspace)
{
    private readonly HashSet<string> _expanded = [with(StringComparer.OrdinalIgnoreCase)];
    private readonly Dictionary<string, string[]> _children = [with(StringComparer.OrdinalIgnoreCase)];

    internal void Visit(string path, FileInfoSnapshot[] entries)
    {
        _children[path] = [.. entries.Where(entry => entry.Directory && !entry.Link).Select(entry => entry.Path)];
        foreach (FileCrumb crumb in Breadcrumbs(path))
        {
            if (!_children.ContainsKey(crumb.Path))
            {
                _children.Add(crumb.Path, workspace.Folders(crumb.Path));
            }
            _expanded.Add(crumb.Path);
        }
    }

    internal void Toggle(string path)
    {
        if (_expanded.Remove(path))
        {
            return;
        }

        _children[path] = workspace.Folders(path);
        _expanded.Add(path);
    }

    internal FileCrumb[] Breadcrumbs(string current)
    {
        Stack<FileCrumb> result = new();
        for (DirectoryInfo? dir = new(current); dir is not null; dir = dir.Parent)
        {
            result.Push(new(dir.FullName, dir.Name, result.Count == 0));
            if (string.Equals(dir.FullName, workspace.Root, StringComparison.OrdinalIgnoreCase))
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
        pending.Push((workspace.Root, 0));
        StringComparer comparer = StringComparer.Create(culture, ignoreCase: true);
        while (pending.TryPop(out (string Path, int Depth) item))
        {
            string name = Path.GetFileName(item.Path);
            _children.TryGetValue(item.Path, out string[]? children);
            bool canExpand = children is not { Length: 0 };
            bool expanded = canExpand && _expanded.Contains(item.Path);
            rows.Add(new FileTreeRow(item.Path, string.IsNullOrEmpty(name) ? item.Path : name,
                (item.Depth * 18).ToString(CultureInfo.InvariantCulture) + "px", expanded, canExpand,
                string.Equals(item.Path, current, StringComparison.OrdinalIgnoreCase)));
            if (expanded && children is not null)
            {
                foreach (string child in children.OrderDescending(comparer))
                {
                    pending.Push((child, item.Depth + 1));
                }
            }
        }

        return [.. rows];
    }
}