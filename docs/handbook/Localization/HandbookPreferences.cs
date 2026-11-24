using System.ComponentModel;
using System.Text.Json;
using Domleaf.Binding;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class HandbookPreferences : INotifyPropertyChanged
{
    private readonly string _settingsPath;
    private string _language = "ru";
    private string _theme = "light";
    private string _problem = "";

    public HandbookPreferences() : this(Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Domleaf", "Handbook", "settings.json")) { }

    internal HandbookPreferences(string settingsPath)
    {
        _settingsPath = Path.GetFullPath(settingsPath);
        Load();
        Ui = new UiText(_language);
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public UiText Ui { get; private set; }
    public string SaveProblem => Translate(_problem);

    public string Language
    {
        get => _language;
        set
        {
            if (value == _language) return;
            if (!IsLanguage(value)) throw new ArgumentOutOfRangeException(nameof(value));
            _language = value;
            Ui = new UiText(value);
            Save();
            Notify(nameof(Language));
            Notify(nameof(Ui));
            Notify(nameof(SaveProblem));
        }
    }

    public string Theme
    {
        get => _theme;
        set
        {
            if (value == _theme) return;
            if (!IsTheme(value)) throw new ArgumentOutOfRangeException(nameof(value));
            _theme = value;
            Save();
            Notify(nameof(Theme));
            Notify(nameof(SaveProblem));
        }
    }

    public string Translate(string russian) => Translate(russian, Language);

    public static string Translate(string russian, string language)
    {
        if (language == "ru" || !HandbookTranslations.Entries.TryGetValue(russian, out var text)) return russian;
        return language switch { "en" => text.English, "zh-Hans" => text.Chinese, _ => russian };
    }

    private static bool IsLanguage(string? value) => value is "ru" or "en" or "zh-Hans";
    private static bool IsTheme(string? value) => value is "light" or "dark";

    private void Load()
    {
        try
        {
            using var file = File.Open(_settingsPath, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
            using var document = JsonDocument.Parse(file);
            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object) return;
            if (root.TryGetProperty("language", out var lang) && lang.ValueKind == JsonValueKind.String && IsLanguage(lang.GetString()))
                _language = lang.GetString()!;
            if (root.TryGetProperty("theme", out var theme) && theme.ValueKind == JsonValueKind.String && IsTheme(theme.GetString()))
                _theme = theme.GetString()!;
        }
        catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException or JsonException) { }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            _problem = "Не удалось прочитать настройки. Используются начальные значения.";
        }
    }

    private void Save()
    {
        string directory = Path.GetDirectoryName(_settingsPath)!;
        string temporaryPath = Path.Combine(directory, Path.GetRandomFileName());
        try
        {
            Directory.CreateDirectory(directory);
            var file = File.Open(temporaryPath, FileMode.CreateNew, FileAccess.Write, FileShare.None);
            try
            {
                using (file)
                    JsonSerializer.Serialize(file, new { language = Language, theme = Theme });

                File.Move(temporaryPath, _settingsPath, overwrite: true);
            }
            finally
            {
                File.Delete(temporaryPath);
            }
            _problem = "";
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            _problem = "Не удалось сохранить настройки. Изменения действуют до закрытия приложения.";
        }
    }

    private void Notify(string name) => PropertyChanged?.Invoke(this, new(name));

}

internal static class HandbookTranslations
{
    internal static readonly Dictionary<string, (string English, string Chinese)> Entries = new(StringComparer.Ordinal);
    internal static readonly Dictionary<string, string> UiKeys = new(StringComparer.Ordinal);

    static HandbookTranslations()
    {
        using var ui = JsonDocument.Parse(HandbookResources.Source("Localization/Ui.json"));
        foreach (var property in ui.RootElement.EnumerateObject())
        {
            var row = ReadRow(property, 3);
            UiKeys.Add(property.Name, row[0]);
            Add(row[0], row[1], row[2]);
        }

        using var articles = JsonDocument.Parse(HandbookResources.Source("Localization/Articles.json"));
        foreach (var property in articles.RootElement.EnumerateObject())
        {
            var row = ReadRow(property, 2);
            Add(property.Name, row[0], row[1]);
        }
    }

    private static string[] ReadRow(JsonProperty property, int length)
    {
        if (property.Value.ValueKind != JsonValueKind.Array || property.Value.GetArrayLength() != length ||
            property.Value.EnumerateArray().Any(item => item.ValueKind != JsonValueKind.String))
            throw new InvalidDataException($"Ожидались строки перевода для «{property.Name}».");

        return property.Value.EnumerateArray().Select(item => item.GetString()!).ToArray();
    }

    private static void Add(string russian, string english, string chinese)
    {
        var text = (english, chinese);
        if (!Entries.TryAdd(russian, text) && Entries[russian] != text)
            throw new InvalidDataException($"Разные переводы для «{russian}».");
    }
}

internal sealed class UiText(string language) : IModelAccessor
{
    public bool TryGet(string name, out object? value)
    {
        if (HandbookTranslations.UiKeys.TryGetValue(name, out string? text))
        {
            value = HandbookPreferences.Translate(text, language);
            return true;
        }
        value = null;
        return false;
    }

    public bool TrySet(string name, object? value) => false;
}
