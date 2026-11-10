using Taskmgr.Models.Startup;

namespace Taskmgr.Abstractions;

internal interface IStartupService
{
    IReadOnlyList<StartupEntry> Read();

    void OpenSettings();
}