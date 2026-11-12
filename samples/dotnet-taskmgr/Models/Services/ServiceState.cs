namespace Taskmgr.Models.Services;

internal enum ServiceState : uint
{
    Stopped = 1,
    StartPending,
    StopPending,
    Running,
    ContinuePending,
    PausePending,
    Paused,
}