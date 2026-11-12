using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Processes;

namespace Taskmgr.Services;

internal class UsageHistory : IUsageHistory
{
    private Dictionary<string, ProcessUsage> _usage = new(StringComparer.OrdinalIgnoreCase);
    private Dictionary<ProcessId, Counters> _previous = [];

    public IReadOnlyCollection<ProcessUsage> Usage => _usage.Values;

    public void Record(Snapshot snapshot)
    {
        Dictionary<string, ProcessUsage> usage = new(_usage.Count, StringComparer.OrdinalIgnoreCase);
        foreach (ProcessUsage known in _usage.Values)
        {
            usage[known.Name] = known with { Running = false };
        }

        Dictionary<ProcessId, Counters> current = new(snapshot.Processes.Count);
        foreach (ProcessReading process in snapshot.Processes)
        {
            ProcessUsage entry = usage.TryGetValue(process.Name, out ProcessUsage? known)
                ? known with { Running = true }
                : new ProcessUsage(process.Name, true, TimeSpan.Zero, 0, 0);
            if (process.CpuTime is { } cpu && process.ReadBytes is { } read && process.WriteBytes is { } written)
            {
                Counters now = new(cpu, read, written);
                if (_previous.TryGetValue(process.Id, out Counters before))
                {
                    entry = entry with
                    {
                        Cpu = entry.Cpu + now.Cpu - before.Cpu,
                        Read = entry.Read + now.Read - before.Read,
                        Written = entry.Written + now.Written - before.Written,
                    };
                }

                current[process.Id] = now;
            }

            usage[process.Name] = entry;
        }

        _usage = usage;
        _previous = current;
    }

    public void Clear()
    {
        _usage.Clear();
    }

    private readonly record struct Counters(TimeSpan Cpu, ulong Read, ulong Written);
}