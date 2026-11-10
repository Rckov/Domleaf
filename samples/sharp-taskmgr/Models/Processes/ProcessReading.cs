using Lavret.Binding.Models;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessReading(
    ProcessId Id,
    string Name,
    string? Path,
    ProcessOwner? Owner,
    int? Threads,
    double? Cpu,
    long? WorkingSet,
    TimeSpan? CpuTime,
    ulong? ReadBytes,
    ulong? WriteBytes,
    double? IoRate,
    bool Hung)
{
    // Services and the kernel run in session 0, and processes without a user have no session to show.
    public bool IsSystem => Owner is null || Owner.SessionId == 0;
}