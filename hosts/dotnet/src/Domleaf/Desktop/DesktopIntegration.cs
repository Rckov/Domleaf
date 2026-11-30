using Domleaf.Storage;
using Domleaf.Interop;

namespace Domleaf.Desktop;

public enum RevealResult : uint { SelectionRequested = 1, ContainerOpened }

/// <summary>Desktop actions submitted on the application thread. A successful launch means
/// the system accepted the target. Cancellation cannot undo an accepted external launch.</summary>
public interface IDesktopIntegration
{
    Task OpenUriAsync(Uri uri, CancellationToken cancellationToken = default);
    Task OpenItemAsync(IStorageItem item, CancellationToken cancellationToken = default);
    Task<RevealResult> RevealAsync(IStorageItem item, CancellationToken cancellationToken = default);
}

internal sealed class DesktopIntegration(Application app) : IDesktopIntegration
{
    public Task OpenUriAsync(Uri uri, CancellationToken cancellationToken = default)
    {
        var core = app.GetActiveCore();
        ArgumentNullException.ThrowIfNull(uri);
        if (!uri.IsAbsoluteUri) throw new ArgumentException("An absolute URI is required.", nameof(uri));
        return core.OpenUri(uri.AbsoluteUri, cancellationToken);
    }
    private ItemHandle Validate(IStorageItem item)
    {
        if (item is not StorageItem owned || owned.Application != app)
            throw new ArgumentException("Expected a storage item from this application.", nameof(item));
        ObjectDisposedException.ThrowIf(owned.Handle.IsClosed, owned);
        return owned.Handle;
    }
    public Task OpenItemAsync(IStorageItem item, CancellationToken cancellationToken = default) =>
        app.GetActiveCore().OpenItem(Validate(item), cancellationToken);
    public Task<RevealResult> RevealAsync(IStorageItem item, CancellationToken cancellationToken = default) =>
        app.GetActiveCore().Reveal(Validate(item), cancellationToken);
}
