using Taskmgr.Models;

namespace Taskmgr.Abstractions;

internal interface ISettingsStore
{
    AppSettings Load();

    void Save(AppSettings settings);
}