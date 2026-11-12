using Domleaf;

namespace Taskmgr.Models.Services;

[BindableModel]
internal record ServiceReading(
    string Name,
    string DisplayName,
    ServiceState State,
    int Pid);