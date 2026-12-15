using Domleaf.Storage;
using Domleaf.Windowing;

namespace Domleaf.Dialogs;

/// <summary>
/// Button combinations supported by a message dialog.
/// </summary>
public enum MessageButtons : uint
{
    /// <summary>
    /// The OK button.
    /// </summary>
    Ok = 1,

    /// <summary>
    /// Offers OK and Cancel.
    /// </summary>
    OkCancel,

    /// <summary>
    /// Offers Yes and No.
    /// </summary>
    YesNo,

    /// <summary>
    /// Offers Yes, No and Cancel.
    /// </summary>
    YesNoCancel
}

/// <summary>
/// Choice returned by a message dialog.
/// </summary>
public enum MessageResult : uint
{
    /// <summary>
    /// The OK button.
    /// </summary>
    Ok = 1,

    /// <summary>
    /// The user chose Cancel or dismissed a dialog that permits cancellation.
    /// </summary>
    Cancel,

    /// <summary>
    /// The user chose Yes.
    /// </summary>
    Yes,

    /// <summary>
    /// The user chose No.
    /// </summary>
    No
}

/// <summary>
/// Text and button choices for a window-owned message.
/// </summary>
public sealed class MessageOptions
{
    /// <summary>
    /// Caption displayed by the platform.
    /// </summary>
    public string Title { get; init; } = string.Empty;

    /// <summary>
    /// Message displayed to the user.
    /// </summary>
    public required string Text
    {
        get; init;
    }

    /// <summary>
    /// Buttons offered to the user.
    /// </summary>
    public MessageButtons Buttons { get; init; } = MessageButtons.Ok;

    /// <summary>
    /// Button activated by Enter, or null for the dialog default.
    /// </summary>
    public MessageResult? DefaultButton
    {
        get; init;
    }
}

/// <summary>
/// Submit on the UI thread of the open owner. Requests share a FIFO queue per owner.
/// Token cancellation, owner closure and application shutdown cancel accepted requests.
/// </summary>
public interface IWindowDialogs
{
    /// <summary>
    /// Opens the owner's file picker.
    /// </summary>
    /// <param name="options">Settings for this request.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the selected files, or an empty list on user dismissal. Dispose each returned item.</returns>
    Task<IReadOnlyList<IStorageFile>> OpenFilesAsync(FileOpenOptions options, CancellationToken cancellationToken = default);

    /// <summary>
    /// Opens the owner's folder picker.
    /// </summary>
    /// <param name="options">Settings for this request.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the selected folders, or an empty list on user dismissal. Dispose each returned item.</returns>
    Task<IReadOnlyList<IStorageFolder>> OpenFoldersAsync(FolderOpenOptions options, CancellationToken cancellationToken = default);

    /// <summary>
    /// Chooses a save destination. Selecting a file leaves its contents unchanged.
    /// </summary>
    /// <param name="options">Settings for this request.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the selected destination, or null on user dismissal. Dispose the returned item.</returns>
    Task<IStorageFile?> SaveFileAsync(FileSaveOptions options, CancellationToken cancellationToken = default);

    /// <summary>
    /// Queues a message on this owner's UI thread. Closing its owner or canceling
    /// the token cancels the operation. Clicking Cancel returns the Cancel choice.
    /// </summary>
    /// <param name="options">Settings for this request.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the choice made in the dialog.</returns>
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
        if (options.SuggestedFileName is "" || options.DefaultExtension is "")
        {
            throw new ArgumentException("Empty save hint.", nameof(options));
        }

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
        if (!Enum.IsDefined(options.Buttons))
        {
            throw new ArgumentOutOfRangeException(nameof(options));
        }

        if (options.DefaultButton is { } choice && !(options.Buttons switch
        {
            MessageButtons.Ok => choice == MessageResult.Ok,
            MessageButtons.OkCancel => choice is MessageResult.Ok or MessageResult.Cancel,
            MessageButtons.YesNo => choice is MessageResult.Yes or MessageResult.No,
            MessageButtons.YesNoCancel => choice is MessageResult.Yes or MessageResult.No or MessageResult.Cancel,
            _ => false
        }))
        {
            throw new ArgumentException("DefaultButton must be one of the offered choices.", nameof(options));
        }

        return core.ShowMessage(window.Id, options, cancellationToken);
    }
}