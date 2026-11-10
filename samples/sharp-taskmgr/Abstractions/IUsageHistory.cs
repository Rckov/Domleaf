using Taskmgr.Models;
using Taskmgr.Models.Processes;

namespace Taskmgr.Abstractions;

internal interface IUsageHistory
{
    IReadOnlyCollection<ProcessUsage> Usage { get; }

    void Record(Snapshot snapshot);

    void Clear();
}