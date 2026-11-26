using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.Services;

internal class FileManagerService : IFileManagerService
{
    public string? ChooseFolder(string title) => FileShell.ChooseFolder(title);

    public FolderListing ReadFolder(
        string path, FolderTree? tree, FileInfoSnapshot? expected, CancellationToken token)
    {
        tree ??= new FolderTree(path);
        if (expected is not null)
        {
            CheckEntry(tree.Root, expected);
        }

        FileInfoSnapshot[] entries = Read(tree.Root, path, token);
        FileCrumb[] crumbs = tree.Breadcrumbs(path);
        for (int i = 1; i < crumbs.Length; i++)
        {
            token.ThrowIfCancellationRequested();
            string parent = crumbs[i - 1].Path;
            string child = crumbs[i].Path;
            if (tree.HasChild(parent, child))
            {
                tree = tree.SetExpanded(parent, true);
                continue;
            }

            string[] children = ReadFolders(tree.Root, parent, token);
            if (!children.Contains(child, StringComparer.OrdinalIgnoreCase))
            {
                throw new DirectoryNotFoundException(child);
            }

            tree = tree.Expand(parent, children);
        }

        string[] folders = [.. entries.Where(entry => entry.Directory && !entry.Link).Select(entry => entry.Path)];
        return new FolderListing(path, tree.Expand(path, folders), entries);
    }

    public FolderTree ToggleFolder(FolderTree tree, string path, CancellationToken token)
    {
        token.ThrowIfCancellationRequested();
        return tree.IsExpanded(path)
            ? tree.SetExpanded(path, false)
            : tree.Expand(path, ReadFolders(tree.Root, path, token));
    }

    public string Create(string root, string directory, string name, bool folder)
    {
        CheckDirectory(root, directory);
        if (string.IsNullOrWhiteSpace(name) || name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0
            || name.EndsWith(' ') || name.EndsWith('.') || IsDeviceName(name))
        {
            throw new FileProblem("FileErrorName");
        }

        string path = Path.Combine(directory, name);
        if (folder)
        {
            FileShell.CreateFolder(path);
        }
        else
        {
            using FileStream created = new(path, FileMode.CreateNew, FileAccess.Write, FileShare.None);
        }

        return path;
    }

    public void OpenFile(string root, FileInfoSnapshot entry)
    {
        CheckEntry(root, entry);
        FileShell.OpenFile(entry.Path);
    }

    public void Recycle(string root, FileInfoSnapshot entry)
    {
        CheckEntry(root, entry);
        FileShell.Recycle(entry.Path);
    }

    private static FileInfoSnapshot[] Read(string root, string path, CancellationToken token)
    {
        CheckDirectory(root, path, token);
        List<FileInfoSnapshot> entries = [];
        foreach (FileSystemInfo info in new DirectoryInfo(path).EnumerateFileSystemInfos())
        {
            token.ThrowIfCancellationRequested();
            try
            {
                entries.Add(ReadEntry(info));
            }
            catch (FileNotFoundException) { }
            catch (DirectoryNotFoundException) { }
        }

        return [.. entries];
    }

    private static string[] ReadFolders(string root, string path, CancellationToken token)
    {
        CheckDirectory(root, path, token);
        List<string> folders = [];
        foreach (DirectoryInfo folder in new DirectoryInfo(path).EnumerateDirectories())
        {
            token.ThrowIfCancellationRequested();
            if (!IsLink(folder))
            {
                folders.Add(folder.FullName);
            }
        }

        return [.. folders];
    }

    private static void CheckEntry(string root, FileInfoSnapshot entry)
    {
        CheckDirectory(root, Path.GetDirectoryName(entry.Path)!);
        FileAttributes attributes = File.GetAttributes(entry.Path);
        if (IsLink(attributes.HasFlag(FileAttributes.Directory) ? new DirectoryInfo(entry.Path) : new FileInfo(entry.Path)))
        {
            throw new FileProblem("FileErrorLink");
        }

        if (attributes.HasFlag(FileAttributes.Directory) != entry.Directory
            || File.GetCreationTimeUtc(entry.Path) != entry.CreatedUtc)
        {
            throw new FileProblem("FileErrorChanged");
        }
    }

    private static void CheckDirectory(string root, string directory, CancellationToken token = default)
    {
        if (!FilePath.Contains(root, directory))
        {
            throw new FileProblem("FileErrorOutside");
        }

        Stack<DirectoryInfo> chain = new();
        for (DirectoryInfo? info = new(directory); info is not null; info = info.Parent)
        {
            chain.Push(info);
            if (string.Equals(info.FullName, root, StringComparison.OrdinalIgnoreCase))
            {
                break;
            }
        }

        foreach (DirectoryInfo info in chain)
        {
            token.ThrowIfCancellationRequested();
            FileAttributes attributes = File.GetAttributes(info.FullName);
            if (!attributes.HasFlag(FileAttributes.Directory))
            {
                throw new DirectoryNotFoundException();
            }
            if (attributes.HasFlag(FileAttributes.ReparsePoint) && info.LinkTarget is not null)
            {
                throw new FileProblem("FileErrorLink");
            }
        }
    }

    private static bool IsLink(FileSystemInfo info) =>
        info.Attributes.HasFlag(FileAttributes.ReparsePoint) && info.LinkTarget is not null;

    private static bool IsDeviceName(string name)
    {
        string stem = name.Split('.')[0].TrimEnd().ToUpperInvariant();
        return stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$"
            || stem.Length == 4 && (stem.StartsWith("COM", StringComparison.Ordinal) || stem.StartsWith("LPT", StringComparison.Ordinal))
                && "123456789¹²³".Contains(stem[3]);
    }

    private static FileInfoSnapshot ReadEntry(FileSystemInfo info)
    {
        FileAttributes attributes = info.Attributes;
        bool directory = attributes.HasFlag(FileAttributes.Directory);
        bool link = IsLink(info);
        return new(info.FullName, info.Name, directory, link, info is FileInfo file && !link ? file.Length : null,
            info.LastWriteTimeUtc, info.CreationTimeUtc);
    }
}