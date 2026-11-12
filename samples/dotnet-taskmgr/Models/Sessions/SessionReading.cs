using Domleaf;

namespace Taskmgr.Models.Sessions;

[BindableModel]
internal record SessionReading(
    int Id,
    string User,
    string Station,
    SessionState State);