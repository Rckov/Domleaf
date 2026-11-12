using Lavret;

namespace Taskmgr.Models.Processes;

[BindableModel]
internal record ProcessId(int Pid, long? Created);