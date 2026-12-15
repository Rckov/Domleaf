using System.Diagnostics.CodeAnalysis;
using Domleaf.Interop;

namespace Domleaf.Storage;

/// <summary>
/// How opening a writable stream affects existing file contents.
/// </summary>
public enum StorageWriteMode : uint
{
    /// <summary>
    /// Creates a file and fails if it already exists.
    /// </summary>
    CreateNew = 1,

    /// <summary>
    /// Creates a file or truncates the existing file.
    /// </summary>
    Replace,

    /// <summary>
    /// Opens a file for writing at the end, creating it if needed.
    /// </summary>
    Append
}

/// <summary>
/// Owns a provider grant. Dispose releases it. The name, URI and optional local path remain readable.
/// </summary>
public interface IStorageItem : IDisposable
{
    /// <summary>
    /// Display name supplied by the storage provider.
    /// </summary>
    string Name
    {
        get;
    }

    /// <summary>
    /// Provider address of the selected item.
    /// </summary>
    Uri Uri
    {
        get;
    }

    /// <summary>
    /// Metadata remains readable after disposal. A provider may omit a filesystem path.
    /// </summary>
    /// <param name="path">Receives the local filesystem path if one is available.</param>
    /// <returns>True if a local path is available.</returns>
    bool TryGetLocalPath([NotNullWhen(true)] out string? path);
}

/// <summary>
/// A selected file with permission to request a stream.
/// </summary>
public interface IStorageFile : IStorageItem
{
    /// <summary>
    /// Submit on the application thread. The caller owns the returned sequential stream.
    /// Stream I/O may run on other threads and outlives both the application and the item.
    /// Dispose starts closing the stream. DisposeAsync waits for it to close.
    /// </summary>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with a caller-owned sequential stream positioned for reading.</returns>
    Task<Stream> OpenReadAsync(CancellationToken cancellationToken = default);

    /// <summary>
    /// Submit on the application thread. The caller owns the returned sequential stream.
    /// Creation and truncation
    /// may take effect before cancellation wins. Closing the item or application leaves open streams usable.
    /// Dispose starts closing the stream. DisposeAsync waits for it to close.
    /// </summary>
    /// <param name="mode">How to open the file for writing.</param>
    /// <param name="cancellationToken">Token that cancels the pending operation.</param>
    /// <returns>Completes with a caller-owned sequential stream opened in the requested mode.</returns>
    Task<Stream> OpenWriteAsync(StorageWriteMode mode, CancellationToken cancellationToken = default);
}

/// <summary>
/// A selected folder that can be passed to desktop operations or used as a picker starting point.
/// </summary>
public interface IStorageFolder : IStorageItem
{
}

internal abstract class StorageItem : IStorageItem
{
    internal Application Application
    {
        get;
    }
    internal ItemHandle Handle
    {
        get;
    }
    private readonly string? _path;
    protected StorageItem(
        Application app,
        ItemHandle handle,
        string name,
        Uri uri,
        string? path)
    {
        Application = app;
        Handle = handle;
        Name = name;
        Uri = uri;
        _path = path;
    }

    public string Name
    {
        get;
    }
    public Uri Uri
    {
        get;
    }

    public bool TryGetLocalPath([NotNullWhen(true)] out string? path)
    {
        path = _path;
        return path != null;
    }
    public void Dispose()
    {
        Handle.Dispose();
    }

    internal static unsafe StorageItem FromBorrowed(Application app, nint pointer)
    {
        var handle = new ItemHandle(pointer);
        try
        {
            NativeItemInfo info = default;
            NativeCore.Check(NativeMethods.ItemInfo(handle, &info));
            var name = ValueMarshaller.Decode(info.Name);
            var uri = new Uri(ValueMarshaller.Decode(info.Uri), UriKind.Absolute);
            var path = info.LocalPath.Length == 0 ? null : ValueMarshaller.Decode(info.LocalPath);
            return info.Kind == 2 ? new StorageFolder(app, handle, name, uri, path)
                                  : new StorageFile(app, handle, name, uri, path);
        }
        catch { handle.Dispose(); throw; }
    }
}

internal sealed class StorageFolder(
    Application app,
    ItemHandle handle,
    string name,
    Uri uri,
    string? path)
    : StorageItem(app, handle, name, uri, path), IStorageFolder;

internal sealed class StorageFile(
    Application app,
    ItemHandle handle,
    string name,
    Uri uri,
    string? path)
    : StorageItem(app, handle, name, uri, path), IStorageFile
{
    public Task<Stream> OpenReadAsync(CancellationToken cancellationToken = default)
    {
        return Open(null, cancellationToken);
    }

    public Task<Stream> OpenWriteAsync(StorageWriteMode mode, CancellationToken cancellationToken = default)
    {
        return Open(mode, cancellationToken);
    }

    private Task<Stream> Open(StorageWriteMode? mode, CancellationToken token)
    {
        var core = Application.GetActiveCore();
        ObjectDisposedException.ThrowIf(Handle.IsClosed, this);
        if (mode.HasValue && !Enum.IsDefined(mode.Value))
        {
            throw new ArgumentOutOfRangeException(nameof(mode));
        }

        return core.OpenStorage(Handle, mode.HasValue ? (uint)mode.Value : 0, token);
    }
}