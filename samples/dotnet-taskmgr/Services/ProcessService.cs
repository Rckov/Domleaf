using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
using Taskmgr.Abstractions;
using Taskmgr.Models.Processes;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal class ProcessService : IProcessService
{
    public void End(ProcessId id)
    {
        using SafeProcessHandle process = Open(id);
        nint handle = process.DangerousGetHandle();
        Check(NativeMethods.IsProcessCritical(handle, out bool critical));
        if (critical || id.Pid == Environment.ProcessId)
        {
            throw new UnauthorizedAccessException();
        }

        Check(NativeMethods.TerminateProcess(handle, 1));
    }

    public void Start(string target, bool elevated)
    {
        ProcessStartInfo start = new(target)
        {
            UseShellExecute = true,
            Verb = elevated ? "runas" : "open",
        };
        Process.Start(start)?.Dispose();
    }

    private SafeProcessHandle Open(ProcessId id)
    {
        if (id.Created is not { } expected)
        {
            throw new UnauthorizedAccessException();
        }

        SafeProcessHandle process = new(
            NativeMethods.OpenProcess(NativeMethods.Terminate | NativeMethods.QueryLimitedInformation, false, id.Pid),
            true);
        try
        {
            if (process.IsInvalid)
            {
                int error = Marshal.GetLastPInvokeError();
                throw error == NativeMethods.InvalidParameter ? new InvalidOperationException() : new Win32Exception(error);
            }

            Check(NativeMethods.GetProcessTimes(
                process.DangerousGetHandle(),
                out long created,
                out _,
                out _,
                out _));
            if (created != expected)
            {
                throw new InvalidOperationException();
            }

            return process;
        }
        catch
        {
            process.Dispose();
            throw;
        }
    }

    private void Check(bool success)
    {
        if (!success)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }
    }
}