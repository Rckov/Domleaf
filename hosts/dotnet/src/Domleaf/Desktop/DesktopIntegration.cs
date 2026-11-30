using Domleaf.Storage;
using Domleaf.Interop;

namespace Domleaf.Desktop;

/// <summary>
/// Action accepted by the file manager.
/// </summary>
public enum RevealResult : uint
{
    /// <summary>
    /// The file manager accepted a request to select the item.
    /// </summary>
    SelectionRequested = 1,

    /// <summary>
    /// The file manager opened the containing folder.
    /// </summary>
    ContainerOpened
}

/// <summary>
/// Desktop actions submitted on the application thread. A successful launch means
/// the system accepted the target. Cancellation cannot undo an accepted external launch.
/// </summary>
public interface IDesktopIntegration
{
    /// <summary>
    /// Asks the platform to open a URI with its registered handler.
    /// </summary>
    /// <param name="uri">Absolute URI to pass to the platform.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes when the platform accepts the launch request.</returns>
    Task OpenUriAsync(Uri uri, CancellationToken cancellationToken = default);

    /// <summary>
    /// Asks the platform to open the selected storage item.
    /// </summary>
    /// <param name="item">Storage item to open or reveal.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes when the platform accepts the request to open the item.</returns>
    Task OpenItemAsync(IStorageItem item, CancellationToken cancellationToken = default);

    /// <summary>
    /// Asks the file manager to show the selected storage item.
    /// </summary>
    /// <param name="item">Storage item to open or reveal.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with the action accepted by the file manager.</returns>
    Task<RevealResult> RevealAsync(IStorageItem item, CancellationToken cancellationToken = default);
}

internal sealed class DesktopIntegration(Application app) : IDesktopIntegration
{
    public Task OpenUriAsync(Uri uri, CancellationToken cancellationToken = default)
    {
        var core = app.GetActiveCore();
        ArgumentNullException.ThrowIfNull(uri);
        if (!uri.IsAbsoluteUri)
        {
            throw new ArgumentException("An absolute URI is required.", nameof(uri));
        }

        return core.OpenUri(uri.AbsoluteUri, cancellationToken);
    }
    private ItemHandle Validate(IStorageItem item)
    {
        if (item is not StorageItem owned || owned.Application != app)
        {
            throw new ArgumentException("Expected a storage item from this application.", nameof(item));
        }

        ObjectDisposedException.ThrowIf(owned.Handle.IsClosed, owned);
        return owned.Handle;
    }
    public Task OpenItemAsync(IStorageItem item, CancellationToken cancellationToken = default)
    {
        return app.GetActiveCore().OpenItem(Validate(item), cancellationToken);
    }

    public Task<RevealResult> RevealAsync(IStorageItem item, CancellationToken cancellationToken = default)
    {
        return app.GetActiveCore().Reveal(Validate(item), cancellationToken);
    }
}
