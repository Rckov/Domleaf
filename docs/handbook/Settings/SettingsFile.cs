using System.Text.Json;

namespace Domleaf.Handbook;

internal sealed record HandbookSettings(string Language = "en", string Theme = "light")
{
    internal static bool SupportsLanguage(string? value) => value is "en" or "ru" or "zh-Hans";
    internal static bool SupportsTheme(string? value) => value is "light" or "dark";
}

internal sealed class SettingsFile(string path)
{
    private static readonly JsonSerializerOptions JsonOptions = new() { PropertyNamingPolicy = JsonNamingPolicy.CamelCase };

    internal HandbookSettings Load()
    {
        try
        {
            using var file = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
            using var document = JsonDocument.Parse(file);
            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
                return new HandbookSettings();

            string? language = ReadString(root, "language");
            string? theme = ReadString(root, "theme");
            var defaults = new HandbookSettings();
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
        var stream = new FileStream(temporary, FileMode.CreateNew, FileAccess.Write, FileShare.None);
        try
        {
            using (stream)
                JsonSerializer.Serialize(stream, settings, JsonOptions);

            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            File.Delete(temporary);
        }
    }

    private static string? ReadString(JsonElement root, string key) =>
        root.TryGetProperty(key, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;
}