using Domleaf;

namespace Taskmgr.Models.Startup;

[BindableModel]
internal record StartupEntry(
    string Name,
    string Command,
    string Source,
    StartupScope Scope);