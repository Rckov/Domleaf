namespace Domleaf.Handbook;

internal sealed class FileProblem(string key) : IOException(key)
{
    internal string Key { get; } = key;
}

internal sealed class FileWorkspace
{
    internal FileWorkspace(string path)
    {
        Root = NormalizePath(path);
        CheckDirectory(Root);
    }

    internal static string NormalizePath(string path)
    {
        string input = path.Trim().Replace('/', Path.DirectorySeparatorChar);
        if (!Path.IsPathFullyQualified(input) || input.StartsWith(@"\\?\", StringComparison.Ordinal)
            || input.StartsWith(@"\\.\", StringComparison.Ordinal))
        {
            throw new FileProblem("FileErrorPath");
        }

        return Path.TrimEndingDirectorySeparator(Path.GetFullPath(input));
    }

    internal string Root { get; }

    internal FileInfoSnapshot[] Read(string path, CancellationToken token)
    {
        CheckDirectory(path, token);
        List<FileInfoSnapshot> entries = [];
        foreach (FileSystemInfo info in new DirectoryInfo(path).EnumerateFileSystemInfos())
        {
            token.ThrowIfCancellationRequested();
            try
            {
                entries.Add(FileInfoSnapshot.From(info));
            }
            catch (FileNotFoundException) { }
            catch (DirectoryNotFoundException) { }
        }

        return [.. entries];
    }

    internal string[] Folders(string path, CancellationToken token)
    {
        CheckDirectory(path, token);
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

    internal string Create(string directory, string name, bool folder)
    {
        CheckDirectory(directory);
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

    internal void CheckEntry(FileInfoSnapshot entry)
    {
        CheckDirectory(Path.GetDirectoryName(entry.Path)!);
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

    internal bool Contains(string directory)
    {
        string relative = Path.GetRelativePath(Root, directory);
        return relative != ".." && !relative.StartsWith(@"..\", StringComparison.Ordinal) && !Path.IsPathRooted(relative);
    }

    private void CheckDirectory(string directory, CancellationToken token = default)
    {
        if (!Contains(directory))
        {
            throw new FileProblem("FileErrorOutside");
        }

        Stack<DirectoryInfo> chain = new();
        for (DirectoryInfo? info = new(directory); info is not null; info = info.Parent)
        {
            chain.Push(info);
            if (string.Equals(info.FullName, Root, StringComparison.OrdinalIgnoreCase))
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

    internal static bool IsLink(FileSystemInfo info) =>
        info.Attributes.HasFlag(FileAttributes.ReparsePoint) && info.LinkTarget is not null;

    private static bool IsDeviceName(string name)
    {
        string stem = name.Split('.')[0].TrimEnd().ToUpperInvariant();
        return stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$"
            || stem.Length == 4 && (stem.StartsWith("COM", StringComparison.Ordinal) || stem.StartsWith("LPT", StringComparison.Ordinal))
                && "123456789¹²³".Contains(stem[3]);
    }
}

internal sealed record FileInfoSnapshot(string Path, string Name, bool Directory, bool Link, long? Bytes, DateTime ModifiedUtc, DateTime CreatedUtc)
{
    internal static FileInfoSnapshot From(FileSystemInfo info)
    {
        FileAttributes attributes = info.Attributes;
        bool directory = attributes.HasFlag(FileAttributes.Directory);
        bool link = FileWorkspace.IsLink(info);
        return new(info.FullName, info.Name, directory, link, info is FileInfo file && !link ? file.Length : null,
            info.LastWriteTimeUtc, info.CreationTimeUtc);
    }
}