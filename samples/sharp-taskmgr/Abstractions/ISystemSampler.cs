using Taskmgr.Models;

namespace Taskmgr.Abstractions;

internal interface ISystemSampler : IDisposable
{
    Snapshot Read();
}