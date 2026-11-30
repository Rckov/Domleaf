using Domleaf.Windowing;
using Domleaf.Storage;

namespace Domleaf.Dialogs;

public enum MessageButtons : uint { Ok = 1, OkCancel, YesNo, YesNoCancel }
public enum MessageResult : uint { Ok = 1, Cancel, Yes, No }

public sealed class MessageOptions
{
    public string Title { get; init; } = string.Empty;
    public required string Text { get; init; }
    public MessageButtons Buttons { get; init; } = MessageButtons.Ok;
    public MessageResult? DefaultButton { get; init; }
}

/// <summary>Submit on the UI thread of the open owner. Requests share a FIFO queue per owner.
/// Token cancellation, owner closure and application shutdown cancel accepted requests.</summary>
public interface IWindowDialogs
{
    /// <summary>Returns independently owned files, or an empty list on user dismissal.</summary>
    Task<IReadOnlyList<IStorageFile>> OpenFilesAsync(FileOpenOptions options, CancellationToken cancellationToken = default);
    /// <summary>Returns independently owned folders, or an empty list on user dismissal.</summary>
    Task<IReadOnlyList<IStorageFolder>> OpenFoldersAsync(FolderOpenOptions options, CancellationToken cancellationToken = default);
    /// <summary>Choosing a file leaves its bytes unchanged. A dismissed save dialog returns null.</summary>
    Task<IStorageFile?> SaveFileAsync(FileSaveOptions options, CancellationToken cancellationToken = default);
    /// <summary>Queues a message on this owner's UI thread. Closing its owner or canceling
    /// the token cancels the operation. Clicking Cancel returns the Cancel choice.</summary>
    Task<MessageResult> ShowMessageAsync(MessageOptions options, CancellationToken cancellationToken = default);
}

internal sealed class WindowDialogs(Window window) : IWindowDialogs
{
    public Task<IReadOnlyList<IStorageFile>> OpenFilesAsync(FileOpenOptions options, CancellationToken cancellationToken = default)
    {
        var core = window.LiveCore();
        ArgumentNullException.ThrowIfNull(options);
        return core.PickItems<IStorageFile>(window, 1, options.Title, options.AllowMultiple,
            options.SuggestedStartFolder, options.FileTypeFilters, null, null, true, cancellationToken);
    }
    public Task<IReadOnlyList<IStorageFolder>> OpenFoldersAsync(FolderOpenOptions options, CancellationToken cancellationToken = default)
    {
        var core = window.LiveCore();
        ArgumentNullException.ThrowIfNull(options);
        return core.PickItems<IStorageFolder>(window, 2, options.Title, options.AllowMultiple,
            options.SuggestedStartFolder, [], null, null, true, cancellationToken);
    }
    public Task<IStorageFile?> SaveFileAsync(FileSaveOptions options, CancellationToken cancellationToken = default)
    {
        var core = window.LiveCore();
        ArgumentNullException.ThrowIfNull(options);
        if (options.SuggestedFileName is "" || options.DefaultExtension is "") throw new ArgumentException("Empty save hint.", nameof(options));
        var task = core.PickItems<IStorageFile>(window, 3, options.Title, false,
            options.SuggestedStartFolder, options.FileTypeChoices, options.SuggestedFileName, options.DefaultExtension,
            options.ConfirmOverwrite, cancellationToken);
        return Selected(task);
        static async Task<IStorageFile?> Selected(Task<IReadOnlyList<IStorageFile>> task) => (await task.ConfigureAwait(false)).SingleOrDefault();
    }

    public Task<MessageResult> ShowMessageAsync(MessageOptions options, CancellationToken cancellationToken = default)
    {
        var core = window.LiveCore();
        ArgumentNullException.ThrowIfNull(options);
        ArgumentNullException.ThrowIfNull(options.Title);
        ArgumentNullException.ThrowIfNull(options.Text);
        if (!Enum.IsDefined(options.Buttons)) throw new ArgumentOutOfRangeException(nameof(options));
        if (options.DefaultButton is {} choice && !(options.Buttons switch
        {
            MessageButtons.Ok => choice == MessageResult.Ok,
            MessageButtons.OkCancel => choice is MessageResult.Ok or MessageResult.Cancel,
            MessageButtons.YesNo => choice is MessageResult.Yes or MessageResult.No,
            MessageButtons.YesNoCancel => choice is MessageResult.Yes or MessageResult.No or MessageResult.Cancel,
            _ => false
        })) throw new ArgumentException("DefaultButton must be one of the offered choices.", nameof(options));
        return core.ShowMessage(window.Id, options, cancellationToken);
    }
}
