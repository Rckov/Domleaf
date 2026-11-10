using Lavret.Binding.Models;

namespace Taskmgr.Models.Sessions;

[GenerateAccessor]
internal record SessionReading(
    int Id,
    string User,
    string Station,
    SessionState State);