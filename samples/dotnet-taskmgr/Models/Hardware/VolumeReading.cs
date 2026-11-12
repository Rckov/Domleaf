using Domleaf;

namespace Taskmgr.Models.Hardware;

[BindableModel]
internal record VolumeReading(
    string Name,
    long Total,
    long Available)
{
    public double Load => (double)(Total - Available) / Total * 100;
}