using Domleaf;

namespace Taskmgr.Models.Processes;

[BindableModel]
internal record ProcessUsage(
    string Name,
    bool Running,
    TimeSpan Cpu,
    ulong Read,
    ulong Written);