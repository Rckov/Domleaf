using Taskmgr.Models.Services;

namespace Taskmgr.Abstractions;

internal interface IServiceController
{
    IReadOnlyList<ServiceReading> Read();

    void Start(string name);

    void Stop(string name);

    void Restart(string name);
}