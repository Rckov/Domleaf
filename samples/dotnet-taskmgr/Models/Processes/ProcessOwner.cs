using Lavret;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessOwner(int SessionId, string User);