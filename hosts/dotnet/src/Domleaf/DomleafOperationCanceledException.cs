using System.Runtime.CompilerServices;

namespace Domleaf;

public enum CancellationReason : uint
{
    Requested = 1,
    OwnerClosed = 2,
    ApplicationStopping = 3,
}

/// <summary>Reports why an accepted SDK operation was canceled.</summary>
public sealed class DomleafOperationCanceledException : OperationCanceledException
{
    internal DomleafOperationCanceledException(CancellationReason reason, CancellationToken token)
        : base($"Domleaf operation canceled ({reason}).", token) => Reason = reason;

    public CancellationReason Reason { get; }

    internal static Task<T> CanceledTask<T>(OperationCanceledException error)
    {
        var builder = AsyncTaskMethodBuilder<T>.Create();
        builder.SetException(error);
        return builder.Task;
    }
}
