using Domleaf.Dom;
using System.Text.Json;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.Services;

internal class SettingsService(string path) : ISettingsService
{
    public bool TryLoad(out HandbookSettings settings)
    {
        settings = new HandbookSettings();
        try
        {
            using FileStream file = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
            using JsonDocument document = JsonDocument.Parse(file);
            JsonElement root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
            {
                return true;
            }

            string? language = ReadString(root, "language");
            string? theme = ReadString(root, "theme");
            settings = new HandbookSettings(
                HandbookSettings.SupportsLanguage(language) ? language! : settings.Language,
                HandbookSettings.SupportsTheme(theme) ? theme! : settings.Theme);
            return true;
        }
        catch (Exception error) when (error is FileNotFoundException or DirectoryNotFoundException or JsonException)
        {
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    public bool TrySave(HandbookSettings settings)
    {
        try
        {
            Write(settings);
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    private void Write(HandbookSettings settings)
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

    private static string? ReadString(JsonElement root, string key)
    {
        return root.TryGetProperty(key, out JsonElement value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;
    }
}