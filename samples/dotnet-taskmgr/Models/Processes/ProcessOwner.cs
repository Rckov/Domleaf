using Lavret;

namespace Taskmgr.Models.Processes;

[BindableModel]
internal record ProcessOwner(int SessionId, string User);