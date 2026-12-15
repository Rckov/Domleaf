using Domleaf.Storage;

namespace Domleaf.Dialogs;

/// <summary>
/// Extensions are written without dots. Selection filters describe the picker UI.
/// </summary>
public sealed class FileTypeFilter
{
    /// <summary>
    /// Label displayed for this file type.
    /// </summary>
    public required string DisplayName
    {
        get; init;
    }

    /// <summary>
    /// Filename extensions offered by this filter.
    /// </summary>
    public IReadOnlyList<string> Extensions { get; init; } = [];

    /// <summary>
    /// Media types used to select matching files.
    /// </summary>
    public IReadOnlyList<string> MimeTypes { get; init; } = [];
}

/// <summary>
/// Selection options for opening files.
/// </summary>
public sealed class FileOpenOptions
{
    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string? Title
    {
        get; init;
    }

    /// <summary>
    /// Whether the user may select more than one item.
    /// </summary>
    public bool AllowMultiple
    {
        get; init;
    }

    /// <summary>
    /// Advisory location from this application. Windows may choose a different folder.
    /// </summary>
    public IStorageFolder? SuggestedStartFolder
    {
        get; init;
    }

    /// <summary>
    /// Filters offered in the picker. The caller still validates the selected file.
    /// </summary>
    public IReadOnlyList<FileTypeFilter> FileTypeFilters { get; init; } = [];
}

/// <summary>
/// Selection options for opening folders.
/// </summary>
public sealed class FolderOpenOptions
{
    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string? Title
    {
        get; init;
    }

    /// <summary>
    /// Whether the user may select more than one item.
    /// </summary>
    public bool AllowMultiple
    {
        get; init;
    }

    /// <summary>
    /// Preferred initial folder. The platform may choose another location.
    /// </summary>
    public IStorageFolder? SuggestedStartFolder
    {
        get; init;
    }
}

/// <summary>
/// Options for choosing a destination file.
/// </summary>
public sealed class FileSaveOptions
{
    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string? Title
    {
        get; init;
    }

    /// <summary>
    /// Preferred initial folder. The platform may choose another location.
    /// </summary>
    public IStorageFolder? SuggestedStartFolder
    {
        get; init;
    }

    /// <summary>
    /// Initial filename offered for editing.
    /// </summary>
    public string? SuggestedFileName
    {
        get; init;
    }

    /// <summary>
    /// File types offered in the save dialog.
    /// </summary>
    public IReadOnlyList<FileTypeFilter> FileTypeChoices { get; init; } = [];

    /// <summary>
    /// Preferred extension for the proposed filename.
    /// </summary>
    public string? DefaultExtension
    {
        get; init;
    }

    /// <summary>
    /// Whether to ask before choosing an existing destination.
    /// </summary>
    public bool ConfirmOverwrite { get; init; } = true;
}