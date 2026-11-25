using System.Globalization;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class FileEntry(FileInfoSnapshot info, UiText ui, CultureInfo culture)
{
    private static readonly string[] s_units = ["FileBytes", "FileKB", "FileMB", "FileGB", "FileTB", "FilePB", "FileEB"];

    internal FileInfoSnapshot Info { get; } = info;
    public string Path => Info.Path;
    public string Name => Info.Name;
    public bool IsDirectory => Info.Directory;
    public string Kind => Info.Link ? "link" : IsDirectory ? "folder" : TypeKey is "FileTypeCSharp" or "FileTypeCpp" or "FileTypeCSharpProject" or "FileTypeCppProject" ? "code" : "file";
    public string Type => TypeKey is { } key ? ui[key] : string.Format(culture, ui["FileTypeExtension"], Extension.TrimStart('.').ToUpperInvariant());
    public string Size => Info.Bytes is { } bytes ? FormatSize(bytes, ui, culture) : "—";
    public string Modified => Info.ModifiedUtc.ToLocalTime().ToString("g", culture);

    internal static FileEntry[] Order(FileInfoSnapshot[] entries, UiText ui, CultureInfo culture, string column, bool descending)
    {
        StringComparer comparer = StringComparer.Create(culture, ignoreCase: true);
        var rows = entries.Select(info => new FileEntry(info, ui, culture)).OrderByDescending(entry => entry.IsDirectory);
        rows = (column, descending) switch
        {
            ("type", true) => rows.ThenByDescending(entry => entry.Type, comparer),
            ("type", false) => rows.ThenBy(entry => entry.Type, comparer),
            ("size", true) => rows.ThenByDescending(entry => entry.Info.Bytes),
            ("size", false) => rows.ThenBy(entry => entry.Info.Bytes),
            ("modified", true) => rows.ThenByDescending(entry => entry.Info.ModifiedUtc),
            ("modified", false) => rows.ThenBy(entry => entry.Info.ModifiedUtc),
            ("name", true) => rows.ThenByDescending(entry => entry.Name, comparer),
            _ => rows
        };
        return [.. rows.ThenBy(entry => entry.Name, comparer)];
    }

    private string Extension => System.IO.Path.GetExtension(Name).ToLowerInvariant();
    private string? TypeKey => Info.Link ? "FileTypeLink" : IsDirectory ? "FileTypeFolder" : Extension switch
    {
        ".csproj" => "FileTypeCSharpProject",
        ".vcxproj" => "FileTypeCppProject",
        ".cs" => "FileTypeCSharp",
        ".cpp" or ".cc" or ".cxx" or ".h" or ".hpp" => "FileTypeCpp",
        ".txt" => "FileTypeText",
        "" => "FileTypeFile",
        _ => null
    };

    private static string FormatSize(long bytes, UiText ui, CultureInfo culture)
    {
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < s_units.Length - 1)
        {
            value /= 1024;
            unit++;
        }

        return $"{value.ToString("0.#", culture)} {ui[s_units[unit]]}";
    }
}

[BindableModel]
internal sealed record FileCrumb(string Path, string Name, bool IsCurrent);

[BindableModel]
internal sealed record FileTreeRow(string Path, string Name, string Indent, bool Expanded, bool CanExpand, bool IsCurrent);