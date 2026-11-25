using System.Text.Json;

namespace Domleaf.Handbook;

internal sealed record HandbookSettings(string Language = "en", string Theme = "light")
{
    internal static bool SupportsLanguage(string? value) => value is "en" or "ru" or "zh-Hans";
    internal static bool SupportsTheme(string? value) => value is "light" or "dark";
}

internal sealed class SettingsFile(string path)
{
    internal HandbookSettings Load()
    {
        try
        {
            using FileStream file = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
            using JsonDocument document = JsonDocument.Parse(file);
            JsonElement root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
            {
                return new HandbookSettings();
            }

            string? language = ReadString(root, "language");
            string? theme = ReadString(root, "theme");
            HandbookSettings defaults = new();
            return new HandbookSettings(
                HandbookSettings.SupportsLanguage(language) ? language! : defaults.Language,
                HandbookSettings.SupportsTheme(theme) ? theme! : defaults.Theme);
        }
        catch (Exception error) when (error is FileNotFoundException or DirectoryNotFoundException or JsonException)
        {
            return new HandbookSettings();
        }
    }

    internal void Save(HandbookSettings settings)
    {
        string directory = Path.GetDirectoryName(Path.GetFullPath(path))!;
        Directory.CreateDirectory(directory);
        string temporary = Path.Combine(directory, Path.GetRandomFileName());
        FileStream stream = new(temporary, FileMode.CreateNew, FileAccess.Write, FileShare.None);
        try
        {
            using (stream)
            {
                JsonSerializer.Serialize(stream, settings, HandbookJsonContext.Default.HandbookSettings);
            }

            File.Move(temporary, path, overwrite: true);
        }
        catch
        {
            File.Delete(temporary);
            throw;
        }
    }

    private static string? ReadString(JsonElement root, string key) =>
        root.TryGetProperty(key, out JsonElement value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;
}