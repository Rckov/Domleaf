using System.Runtime.CompilerServices;

namespace Domleaf;

/// <summary>
/// Identifies what canceled an accepted operation.
/// </summary>
public enum CancellationReason : uint
{
    /// <summary>
    /// The caller requested cancellation.
    /// </summary>
    Requested = 1,

    /// <summary>
    /// The owning window closed.
    /// </summary>
    OwnerClosed = 2,

    /// <summary>
    /// The application began shutting down.
    /// </summary>
    ApplicationStopping = 3,
}

/// <summary>
/// Reports why an accepted SDK operation was canceled.
/// </summary>
public sealed class DomleafOperationCanceledException : OperationCanceledException
{
    internal DomleafOperationCanceledException(CancellationReason reason, CancellationToken token)
        : base($"Domleaf operation canceled ({reason}).", token) => Reason = reason;

    /// <summary>
    /// Cause of cancellation reported by the engine.
    /// </summary>
    public CancellationReason Reason { get; }

    internal static Task<T> CanceledTask<T>(OperationCanceledException error)
    {
        var builder = AsyncTaskMethodBuilder<T>.Create();
        builder.SetException(error);
        return builder.Task;
    }
}
