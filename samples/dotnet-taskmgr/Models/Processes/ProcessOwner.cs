using Domleaf;

namespace Taskmgr.Models.Processes;

[BindableModel]
internal record ProcessOwner(int SessionId, string User);