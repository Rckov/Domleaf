using Lavret;

namespace Taskmgr.Models.Services;

[GenerateAccessor]
internal record ServiceReading(
    string Name,
    string DisplayName,
    ServiceState State,
    int Pid);