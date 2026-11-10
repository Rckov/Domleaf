using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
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
        TrafficScale = MinimumTraffic;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    public string Host { get; } = Environment.MachineName;

    public ObservableCollection<double?> Cpu { get; } = new(new double?[Points]);

    public ObservableCollection<double?> Memory { get; } = new(new double?[Points]);

    public ObservableCollection<double?> Disk { get; } = new(new double?[Points]);

    public ObservableCollection<double?> Network { get; } = new(new double?[Points]);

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
        Push(Cpu, snapshot.Cpu);
        Push(Memory, snapshot.Memory.Load);
        Push(Disk, snapshot.DiskActive);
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
        for (int index = 0; index < Points; index++)
        {
            Network[index] = _traffic[index] / scale * 100;
        }
    }

    private void Push(ObservableCollection<double?> series, double? value)
    {
        series.RemoveAt(0);
        series.Add(value);
    }
}