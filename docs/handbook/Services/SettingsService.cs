using System.Text.Json;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services;

internal class SettingsService(string path)
{
    internal bool TryLoad(out HandbookSettings settings)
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

    internal bool TrySave(HandbookSettings settings)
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
        string? value = null;
        foreach (JsonProperty property in root.EnumerateObject())
        {
            try
            {
                if (!property.NameEquals(key))
                {
                    continue;
                }

                // The last matching property wins even if its value cannot be decoded.
                value = null;
                if (property.Value.ValueKind == JsonValueKind.String)
                {
                    value = property.Value.GetString();
                }
            }
            catch (InvalidOperationException)
            {
                // An unpaired UTF-16 surrogate can occur in either a key or its value.
            }
        }

        return value;
    }
}