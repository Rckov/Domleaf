using System.Globalization;
using System.Text.Json;
using Domleaf.Binding;

namespace Domleaf.Handbook.Localization;

internal class UiText(string language) : IModelAccessor
{
    private static readonly Dictionary<string, string[]> s_translations = LoadTranslations();

    private readonly int _column = language switch
    {
        "ru" => 0,
        "en" => 1,
        "zh-Hans" => 2,
        _ => throw new ArgumentOutOfRangeException(nameof(language), language, null)
    };

    public string this[string key] => s_translations[key][_column];
    internal CultureInfo Culture { get; } = CultureInfo.GetCultureInfo(language);

    internal static IEnumerable<string> AllTranslations(string key) => s_translations[key];

    public bool TryGet(string name, out object? value)
    {
        value = s_translations.TryGetValue(name, out string[]? translations) ? translations[_column] : null;
        return value is not null;
    }

    public bool TrySet(string name, object? value) => false;

    private static Dictionary<string, string[]> LoadTranslations()
    {
        Dictionary<string, string[]> translations = [with(StringComparer.Ordinal)];
        foreach (string file in new[] { "Ui", "Articles", "Files" })
        {
            string json = HandbookResources.Source($"Localization/{file}.json");
            var rows = JsonSerializer.Deserialize(json, HandbookJsonContext.Default.Translations)
                ?? throw new InvalidDataException($"Empty translation file: {file}.json.");
            foreach (var (key, values) in rows)
            {
                if (values is not { Length: 3 } || Array.Exists(values, string.IsNullOrWhiteSpace))
                {
                    throw new InvalidDataException($"Missing translation in {file}.json for '{key}'.");
                }

                translations.Add(key, values);
            }
        }

        return translations;
    }
}