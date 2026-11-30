using Domleaf.Storage;

namespace Domleaf.Dialogs;

/// <summary>Extensions are written without dots. Selection filters describe the picker UI.</summary>
public sealed class FileTypeFilter
{
    public required string DisplayName { get; init; }
    public IReadOnlyList<string> Extensions { get; init; } = [];
    public IReadOnlyList<string> MimeTypes { get; init; } = [];
}
public sealed class FileOpenOptions
{
    public string? Title { get; init; }
    public bool AllowMultiple { get; init; }
    /// <summary>Advisory location from this application. Windows may choose a different folder.</summary>
    public IStorageFolder? SuggestedStartFolder { get; init; }
    public IReadOnlyList<FileTypeFilter> FileTypeFilters { get; init; } = [];
}
public sealed class FolderOpenOptions
{
    public string? Title { get; init; }
    public bool AllowMultiple { get; init; }
    public IStorageFolder? SuggestedStartFolder { get; init; }
}
public sealed class FileSaveOptions
{
    public string? Title { get; init; }
    public IStorageFolder? SuggestedStartFolder { get; init; }
    public string? SuggestedFileName { get; init; }
    public IReadOnlyList<FileTypeFilter> FileTypeChoices { get; init; } = [];
    public string? DefaultExtension { get; init; }
    public bool ConfirmOverwrite { get; init; } = true;
}
