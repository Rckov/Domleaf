using Lavret.Binding.Models;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessUsage(
    string Name,
    bool Running,
    TimeSpan Cpu,
    ulong Read,
    ulong Written);