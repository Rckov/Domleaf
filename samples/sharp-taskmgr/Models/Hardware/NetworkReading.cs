using Lavret.Binding.Models;

namespace Taskmgr.Models.Hardware;

[GenerateAccessor]
internal record NetworkReading(
    string Name,
    long Speed,
    double? Download,
    double? Upload)
{
    public double? Load => Speed > 0 && Download + Upload is { } bytes ? Math.Min(bytes * 8 / Speed * 100, 100) : null;
}