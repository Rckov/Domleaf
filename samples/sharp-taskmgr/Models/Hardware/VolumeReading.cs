using Lavret.Binding.Models;

namespace Taskmgr.Models.Hardware;

[GenerateAccessor]
internal record VolumeReading(
    string Name,
    string Label,
    long Total,
    long Available)
{
    public double Load => (double)(Total - Available) / Total * 100;
}