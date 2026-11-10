using Lavret.Binding.Models;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessId(int Pid, long? Created);