using Lavret;

namespace Taskmgr.Models.Startup;

[GenerateAccessor]
internal record StartupEntry(
    string Name,
    string Command,
    string Source,
    StartupScope Scope);