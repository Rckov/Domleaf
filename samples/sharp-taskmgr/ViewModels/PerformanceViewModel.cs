using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class PerformanceViewModel : ObservableObject
{
    private const int Points = 60;

    // Throughput scale floor, so that an idle network does not fill the chart.
    private const double MinimumTraffic = 128 * 1024;

    private readonly double?[] _traffic = new double?[Points];

    public PerformanceViewModel(ILocalizer strings, ISnapshotLoop loop)
    {
        Strings = strings;
        Show = new RelayCommand<string>(resource => Resource = resource!);
        Resource = "Cpu";
        Cpu = new double?[Points];
        Memory = new double?[Points];
        Disk = new double?[Points];
        Network = new double?[Points];
        TrafficScale = MinimumTraffic;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    public string Host { get; } = Environment.MachineName;

    [ObservableProperty]
    public partial IReadOnlyList<double?> Cpu { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<double?> Memory { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<double?> Disk { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<double?> Network { get; private set; }

    [ObservableProperty]
    public partial Snapshot? Latest { get; private set; }

    [ObservableProperty]
    public partial string Resource { get; private set; }

    [ObservableProperty]
    public partial double TrafficScale { get; private set; }

    public IRelayCommand Show { get; }

    private void Update(Snapshot snapshot)
    {
        Latest = snapshot;
        Cpu = Push(Cpu, snapshot.Cpu);
        Memory = Push(Memory, snapshot.Memory.Load);
        Disk = Push(Disk, snapshot.DiskActive);
        Array.Copy(
            _traffic,
            1,
            _traffic,
            0,
            Points - 1);
        _traffic[^1] = snapshot.Traffic;

        double scale = MinimumTraffic;
        foreach (double? traffic in _traffic)
        {
            if (traffic > scale)
            {
                scale = traffic.Value;
            }
        }

        TrafficScale = scale;
        double?[] network = new double?[Points];
        for (int index = 0; index < Points; index++)
        {
            network[index] = _traffic[index] / scale * 100;
        }

        Network = network;
    }

    private static double?[] Push(IReadOnlyList<double?> series, double? value)
    {
        double?[] next = new double?[Points];
        for (int index = 1; index < Points; index++)
        {
            next[index - 1] = series[index];
        }

        next[^1] = value;
        return next;
    }
}