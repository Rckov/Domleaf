using System.ComponentModel;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Hardware;
using Taskmgr.Models.Processes;
using Taskmgr.Models.Services;
using Taskmgr.Models.Sessions;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class SystemSampler : ISystemSampler
{
    private const string Total = "_Total";

    private readonly PerformanceCounters _counters = new();
    private readonly IProcessSampler _processes;
    private readonly IServiceController _services;
    private readonly ISessionService _sessions;
    private readonly string _processor;
    private Dictionary<string, (long Received, long Sent)> _networkBytes = new(StringComparer.Ordinal);
    private TimeSpan _previousTime;
    private TimeSpan _volumesReadAt;
    private TimeSpan _administrationReadAt;
    private IReadOnlyList<VolumeReading> _volumes = [];
    private IReadOnlyList<ServiceReading> _serviceReadings = [];
    private IReadOnlyList<SessionReading> _sessionReadings = [];

    public SystemSampler(IProcessSampler processes, IServiceController services, ISessionService sessions)
    {
        _processes = processes;
        _services = services;
        _sessions = sessions;
        _counters.Add("cores", @"\Processor Information(*)\% Processor Time");
        _counters.Add("frequency", @"\Processor Information(_Total)\Processor Frequency");
        _counters.Add("diskIdle", @"\PhysicalDisk(*)\% Idle Time");
        _counters.Add("diskRead", @"\PhysicalDisk(*)\Disk Read Bytes/sec");
        _counters.Add("diskWrite", @"\PhysicalDisk(*)\Disk Write Bytes/sec");
        _counters.Collect();
        using RegistryKey processor = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0")!;
        _processor = ((string)processor.GetValue("ProcessorNameString")!).Trim();
    }

    public Snapshot Read()
    {
        TimeSpan now = TimeSpan.FromMilliseconds(Environment.TickCount64);
        double seconds = _previousTime == TimeSpan.Zero ? 0 : (now - _previousTime).TotalSeconds;
        _previousTime = now;
        _counters.Collect();
        Dictionary<string, double> loads = _counters.Read("cores");
        List<double> cores = [];
        foreach (KeyValuePair<string, double> load in loads)
        {
            if (!load.Key.Contains(Total, StringComparison.Ordinal))
            {
                cores.Add(load.Value);
            }
        }

        double? cpu = loads.TryGetValue(Total, out double cpuTotal) ? Math.Clamp(cpuTotal, 0, 100) : null;
        double? frequency = _counters.Read("frequency").TryGetValue(Total, out double mhz) ? mhz : null;
        double? diskActive = _counters.Read("diskIdle").TryGetValue(Total, out double idle)
            ? Math.Clamp(100 - idle, 0, 100)
            : null;
        double? diskRead = _counters.Read("diskRead").TryGetValue(Total, out double read) ? read : null;
        double? diskWrite = _counters.Read("diskWrite").TryGetValue(Total, out double written) ? written : null;
        IReadOnlyList<NetworkReading> networks = ReadNetworks(seconds);
        IReadOnlyList<ProcessReading> processes = _processes.Read(seconds);
        if (_volumesReadAt == TimeSpan.Zero || (now - _volumesReadAt).TotalSeconds >= 5)
        {
            _volumes = ReadVolumes();
            _volumesReadAt = now;
        }

        ReadAdministration(now);
        return new Snapshot(
            now,
            _processor,
            cpu,
            frequency,
            cores,
            ReadMemory(),
            diskActive,
            diskRead,
            diskWrite,
            _volumes,
            networks,
            processes,
            _serviceReadings,
            _sessionReadings);
    }

    public void Dispose() => _counters.Dispose();

    private void ReadAdministration(TimeSpan now)
    {
        if (_administrationReadAt != TimeSpan.Zero && (now - _administrationReadAt).TotalSeconds < 3)
        {
            return;
        }

        _administrationReadAt = now;
        try
        {
            _serviceReadings = _services.Read();
        }
        catch (Win32Exception exception) when (exception.NativeErrorCode == 5)
        {
            _serviceReadings = [];
        }

        try
        {
            _sessionReadings = _sessions.Read();
        }
        catch (Win32Exception exception) when (exception.NativeErrorCode == 5)
        {
            _sessionReadings = [];
        }
    }

    private MemoryReading ReadMemory()
    {
        MemoryStatus memory = new() { Length = (uint)sizeof(MemoryStatus) };
        PerformanceInfo performance = new();
        if (!NativeMethods.GetMemoryStatus(ref memory)
            || !NativeMethods.GetPerformanceInfo(ref performance, (uint)sizeof(PerformanceInfo)))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        long page = (long)performance.PageSize;
        return new MemoryReading(
            (long)memory.TotalPhysical,
            (long)memory.AvailablePhysical,
            (long)performance.SystemCache * page,
            (long)performance.CommitTotal * page,
            (long)performance.CommitLimit * page,
            (long)performance.KernelPaged * page,
            (long)performance.KernelNonPaged * page,
            performance.HandleCount,
            performance.ThreadCount);
    }

    private List<VolumeReading> ReadVolumes()
    {
        List<VolumeReading> volumes = [];
        foreach (DriveInfo drive in DriveInfo.GetDrives())
        {
            if (drive.DriveType is DriveType.Fixed or DriveType.Removable && drive.IsReady)
            {
                volumes.Add(new VolumeReading(
                    drive.Name,
                    drive.VolumeLabel,
                    drive.TotalSize,
                    drive.AvailableFreeSpace));
            }
        }

        return volumes;
    }

    private List<NetworkReading> ReadNetworks(double seconds)
    {
        List<NetworkReading> readings = [];
        Dictionary<string, (long Received, long Sent)> current = new(StringComparer.Ordinal);
        foreach (NetworkInterface adapter in NetworkInterface.GetAllNetworkInterfaces())
        {
            if (adapter.OperationalStatus != OperationalStatus.Up || adapter.NetworkInterfaceType == NetworkInterfaceType.Loopback)
            {
                continue;
            }

            IPInterfaceStatistics statistics = adapter.GetIPStatistics();
            long received = statistics.BytesReceived;
            long sent = statistics.BytesSent;
            double? download = null;
            double? upload = null;
            if (seconds > 0 && _networkBytes.TryGetValue(adapter.Id, out (long Received, long Sent) before))
            {
                download = received >= before.Received ? (received - before.Received) / seconds : null;
                upload = sent >= before.Sent ? (sent - before.Sent) / seconds : null;
            }

            current[adapter.Id] = (received, sent);
            readings.Add(new NetworkReading(
                adapter.Name,
                adapter.Speed,
                download,
                upload));
        }

        _networkBytes = current;
        return readings;
    }
}