using Taskmgr.Models;

namespace Taskmgr.Abstractions;

internal interface ISnapshotLoop : IDisposable
{
    event Action<Snapshot>? Updated;

    int Interval { get; set; }

    void Start();
}