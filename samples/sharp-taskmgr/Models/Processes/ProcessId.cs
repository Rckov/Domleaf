using Lavret;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessId(int Pid, long? Created);