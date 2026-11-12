using Lavret;

namespace Taskmgr.Models.Hardware;

[BindableModel]
internal record VolumeReading(
    string Name,
    string Label,
    long Total,
    long Available)
{
    public double Load => (double)(Total - Available) / Total * 100;
}