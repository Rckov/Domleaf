using Taskmgr.Models.Processes;

namespace Taskmgr.Abstractions;

internal interface IProcessSampler
{
    IReadOnlyList<ProcessReading> Read(double elapsedSeconds);
}