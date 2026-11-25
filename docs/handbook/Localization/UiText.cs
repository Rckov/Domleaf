using System.Text.Json;
using Domleaf.Binding;

namespace Domleaf.Handbook;

internal sealed class UiText(string language) : IModelAccessor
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

    internal static IEnumerable<string> AllTranslations(string key) => s_translations[key];

    public bool TryGet(string name, out object? value)
    {
        if (s_translations.TryGetValue(name, out string[]? translations))
        {
            value = translations[_column];
            return true;
        }

        value = null;
        return false;
    }

    public bool TrySet(string name, object? value) => false;

    private static Dictionary<string, string[]> LoadTranslations()
    {
        Dictionary<string, string[]> translations = [with(StringComparer.Ordinal)];
        foreach (string file in new[] { "Ui", "Articles", "Files" })
        {
            using JsonDocument document = JsonDocument.Parse(HandbookResources.Source($"Localization/{file}.json"));
            foreach (JsonProperty row in document.RootElement.EnumerateObject())
            {
                string?[] values = [.. row.Value.EnumerateArray().Select(value => value.GetString())];
                if (values.Length != 3 || Array.Exists(values, string.IsNullOrWhiteSpace))
                {
                    throw new InvalidDataException($"Missing translation in {file}.json for '{row.Name}'.");
                }

                translations.Add(row.Name, values!);
            }
        }

        return translations;
    }
}