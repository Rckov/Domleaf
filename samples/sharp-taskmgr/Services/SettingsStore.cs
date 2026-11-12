using System.Text.Json;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.Services;

internal class SettingsStore : ISettingsStore
{
    private readonly string _path = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Taskmgr",
        "settings.json");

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
        Directory.CreateDirectory(Path.GetDirectoryName(_path)!);
        using FileStream stream = File.Create(_path);
        JsonSerializer.Serialize(stream, settings, SettingsJson.Default.AppSettings);
    }
}