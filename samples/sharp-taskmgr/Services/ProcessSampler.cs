using System.ComponentModel;
using System.Diagnostics;
using Taskmgr.Abstractions;
using Taskmgr.Models.Processes;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class ProcessSampler(ISessionService sessions) : IProcessSampler
{
    // Windows paths are limited to 32767 characters.
    private readonly char[] _path = new char[32768];
    private Dictionary<ProcessId, Previous> _previous = [];

    public IReadOnlyList<ProcessReading> Read(double elapsedSeconds)
    {
        IReadOnlyDictionary<int, ProcessOwner> owners = sessions.ReadOwners();
        List<ProcessReading> readings = [];
        Dictionary<ProcessId, Previous> current = [];
        foreach (Process process in Process.GetProcesses())
        {
            using (process)
            {
                if (process.Id == 0)
                {
                    continue;
                }

                ProcessOwner? owner = owners.TryGetValue(process.Id, out ProcessOwner? found) ? found : null;
                if (Describe(process, owner, elapsedSeconds, current) is { } reading)
                {
                    readings.Add(reading);
                }
            }
        }

        _previous = current;
        return readings;
    }

    private ProcessReading? Describe(
        Process process,
        ProcessOwner? owner,
        double elapsedSeconds,
        Dictionary<ProcessId, Previous> current)
    {
        string name = process.ProcessName;
        try
        {
            ProcessId id = new(process.Id, process.StartTime.ToUniversalTime().ToFileTimeUtc());
            TimeSpan cpuTime = process.TotalProcessorTime;
            (ulong Read, ulong Written)? io = ReadIo(process.Id);
            double? cpu = null;
            double? ioRate = null;
            bool known = _previous.TryGetValue(id, out Previous before);
            if (known && elapsedSeconds > 0)
            {
                double cpuTicks = elapsedSeconds * TimeSpan.TicksPerSecond * Environment.ProcessorCount;
                cpu = Math.Clamp((cpuTime.Ticks - before.CpuTicks) / cpuTicks * 100, 0, 100);
                if (io is { } now && before.Io is { } then)
                {
                    ioRate = (now.Read - then.Read + now.Written - then.Written) / elapsedSeconds;
                }
            }

            // The image of a running process never changes, so it is read once.
            string? path = known ? before.Path : ReadPath(process.Id);
            current[id] = new Previous(cpuTime.Ticks, io, path);
            return new ProcessReading(
                id,
                name,
                path,
                owner,
                process.Threads.Count,
                cpu,
                process.WorkingSet64,
                cpuTime,
                io?.Read,
                io?.Written,
                ioRate,
                NativeMethods.IsHungAppWindow(process.MainWindowHandle));
        }
        catch (Win32Exception)
        {
            return new ProcessReading(
                new ProcessId(process.Id, null),
                name,
                null,
                owner,
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                false);
        }
        catch (InvalidOperationException)
        {
            return null;
        }
    }

    private (ulong Read, ulong Written)? ReadIo(int pid)
    {
        nint handle = NativeMethods.OpenProcess(NativeMethods.QueryLimitedInformation, false, pid);
        if (handle == 0)
        {
            return null;
        }

        try
        {
            return NativeMethods.GetProcessIoCounters(handle, out IoCounters io)
                ? (io.ReadTransferCount, io.WriteTransferCount)
                : null;
        }
        finally
        {
            NativeMethods.CloseHandle(handle);
        }
    }

    private string? ReadPath(int pid)
    {
        nint handle = NativeMethods.OpenProcess(NativeMethods.QueryLimitedInformation, false, pid);
        if (handle == 0)
        {
            return null;
        }

        try
        {
            uint length = (uint)_path.Length;
            fixed (char* pointer = _path)
            {
                return NativeMethods.QueryFullProcessImageName(handle, 0, pointer, ref length)
                    ? new string(_path, 0, (int)length)
                    : null;
            }
        }
        finally
        {
            NativeMethods.CloseHandle(handle);
        }
    }

    private readonly record struct Previous(long CpuTicks, (ulong Read, ulong Written)? Io, string? Path);
}