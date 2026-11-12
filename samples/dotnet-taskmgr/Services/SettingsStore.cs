using System.Text.Json;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.Services;

internal class SettingsStore : ISettingsStore
{
    private readonly string _path = Path.Combine(AppContext.BaseDirectory, "settings.json");

    public AppSettings Load()
    {
        if (!File.Exists(_path))
        {
            return AppSettings.Default;
        }

        using FileStream stream = File.OpenRead(_path);
        return JsonSerializer.Deserialize(stream, SettingsJson.Default.AppSettings)
            ?? throw new InvalidDataException($"The settings file '{_path}' is empty.");
    }

    public void Save(AppSettings settings)
    {
        using FileStream stream = File.Create(_path);
        JsonSerializer.Serialize(stream, settings, SettingsJson.Default.AppSettings);
    }
}