using Domleaf;

namespace Taskmgr.Models.Hardware;

[BindableModel]
internal record MemoryReading(
    long Total,
    long Available,
    long Cache,
    long Committed,
    long CommitLimit,
    long PagedPool,
    long NonPagedPool,
    uint Handles,
    uint Threads)
{
    public long Used => Total - Available;

    public double Load => (double)Used / Total * 100;
}