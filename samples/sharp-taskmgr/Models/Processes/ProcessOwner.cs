using Lavret.Binding.Models;

namespace Taskmgr.Models.Processes;

[GenerateAccessor]
internal record ProcessOwner(int SessionId, string User);