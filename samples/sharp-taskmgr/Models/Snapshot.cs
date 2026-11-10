using Lavret.Binding.Models;
using Taskmgr.Models.Hardware;
using Taskmgr.Models.Processes;
using Taskmgr.Models.Services;
using Taskmgr.Models.Sessions;

namespace Taskmgr.Models;

[GenerateAccessor]
internal record Snapshot(
    TimeSpan Time,
    string Processor,
    double? Cpu,
    double? Frequency,
    IReadOnlyList<double> Cores,
    MemoryReading Memory,
    double? DiskActive,
    double? DiskRead,
    double? DiskWrite,
    IReadOnlyList<VolumeReading> Volumes,
    IReadOnlyList<NetworkReading> Networks,
    IReadOnlyList<ProcessReading> Processes,
    IReadOnlyList<ServiceReading> Services,
    IReadOnlyList<SessionReading> Sessions)
{
    public double? DiskRate => DiskRead + DiskWrite;

    public double? Download => Sum(upload: false);

    public double? Upload => Sum(upload: true);

    public double? Traffic => Download + Upload;

    private double? Sum(bool upload)
    {
        double? total = null;
        foreach (NetworkReading network in Networks)
        {
            if ((upload ? network.Upload : network.Download) is { } rate)
            {
                total = (total ?? 0) + rate;
            }
        }

        return total;
    }
}