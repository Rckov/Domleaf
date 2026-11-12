using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Taskmgr.Abstractions;
using Taskmgr.Models.Services;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class ServiceController : IServiceController
{
    private const uint ManagerConnect = 0x0001;
    private const uint ManagerEnumerate = 0x0004;
    private const uint ServiceQueryStatus = 0x0004;
    private const uint ServiceStart = 0x0010;
    private const uint ServiceStop = 0x0020;
    private const uint ServiceControlStop = 1;
    private const uint Win32Services = 0x30;
    private const uint AllStates = 3;
    private const int MoreData = 234;

    private static readonly TimeSpan s_stopTimeout = TimeSpan.FromSeconds(30);

    public IReadOnlyList<ServiceReading> Read()
    {
        using ServiceHandle manager = OpenManager(ManagerEnumerate);
        List<ServiceReading> services = [];
        byte[] buffer = new byte[64 * 1024];
        uint resume = 0;
        bool complete;
        do
        {
            fixed (byte* pointer = buffer)
            {
                complete = NativeMethods.EnumServicesStatusEx(
                    manager.DangerousGetHandle(),
                    0,
                    Win32Services,
                    AllStates,
                    pointer,
                    (uint)buffer.Length,
                    out _,
                    out uint count,
                    ref resume,
                    null);
                int error = complete ? 0 : Marshal.GetLastPInvokeError();
                if (!complete && error != MoreData)
                {
                    throw new Win32Exception(error);
                }

                ServiceEntry* entries = (ServiceEntry*)pointer;
                for (int index = 0; index < count; index++)
                {
                    ServiceEntry entry = entries[index];
                    services.Add(new ServiceReading(
                        new string((char*)entry.Name),
                        new string((char*)entry.DisplayName),
                        (ServiceState)entry.Status.State,
                        (int)entry.Status.Pid));
                }
            }
        }
        while (!complete);
        return services;
    }

    public void Start(string name) => Change(name, start: true);

    public void Stop(string name) => Change(name, start: false);

    public void Restart(string name)
    {
        Stop(name);
        using ServiceHandle manager = OpenManager(ManagerConnect);
        using ServiceHandle service = OpenService(manager, name, ServiceQueryStatus);
        Stopwatch clock = Stopwatch.StartNew();
        while (true)
        {
            if (!NativeMethods.QueryServiceStatusEx(
                service.DangerousGetHandle(),
                0,
                out ServiceProcessStatus status,
                (uint)sizeof(ServiceProcessStatus),
                out _))
            {
                throw new Win32Exception(Marshal.GetLastPInvokeError());
            }

            if ((ServiceState)status.State == ServiceState.Stopped)
            {
                Start(name);
                return;
            }

            if (clock.Elapsed >= s_stopTimeout)
            {
                throw new TimeoutException();
            }

            Thread.Sleep(200);
        }
    }

    private ServiceHandle OpenManager(uint access)
    {
        nint handle = NativeMethods.OpenSCManager(null, null, access);
        if (handle == 0)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        return new ServiceHandle(handle);
    }

    private ServiceHandle OpenService(ServiceHandle manager, string name, uint access)
    {
        nint handle = NativeMethods.OpenService(manager.DangerousGetHandle(), name, access);
        if (handle == 0)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        return new ServiceHandle(handle);
    }

    private void Change(string name, bool start)
    {
        using ServiceHandle manager = OpenManager(ManagerConnect);
        using ServiceHandle service = OpenService(manager, name, ServiceQueryStatus | (start ? ServiceStart : ServiceStop));
        nint handle = service.DangerousGetHandle();
        bool accepted = start
            ? NativeMethods.StartService(handle, 0, 0)
            : NativeMethods.ControlService(handle, ServiceControlStop, out _);
        if (!accepted)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }
    }

    private class ServiceHandle : SafeHandle
    {
        public ServiceHandle(nint value)
            : base(0, ownsHandle: true)
        {
            SetHandle(value);
        }

        public override bool IsInvalid => handle == 0;

        protected override bool ReleaseHandle() => NativeMethods.CloseServiceHandle(handle);
    }
}