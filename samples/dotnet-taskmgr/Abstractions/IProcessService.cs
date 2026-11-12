using Taskmgr.Models.Processes;

namespace Taskmgr.Abstractions;

internal interface IProcessService
{
    void End(ProcessId id);

    void Start(string target, bool elevated);
}