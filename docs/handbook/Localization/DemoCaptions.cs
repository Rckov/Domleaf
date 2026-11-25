using System.Text.Encodings.Web;
using System.Text.Json;

namespace Domleaf.Handbook;

internal static class DemoCaptions
{
    private static readonly Dictionary<string, Dictionary<string, string[]>> s_topics = JsonSerializer.Deserialize(
        HandbookResources.Source("Localization/Demos.json"), HandbookJsonContext.Default.DemoTranslations)
        ?? throw new InvalidDataException("The demo translation catalog is empty.");

    internal static void Register(Application application, string topic, SettingsViewModel settings)
    {
        Dictionary<string, string[]> captions = s_topics[topic];
        application.AddConverter(ConverterName(topic), value =>
            value is string text && captions.TryGetValue(text, out string[]? translations)
                ? Translate(text, translations, settings.Language)
                : value);
    }

    internal static string Registration(string topic, string language, bool csharp)
    {
        string name = ConverterName(topic);
        if (language == "ru")
        {
            return csharp
                ? $"application.AddConverter(\"{name}\", value => value);"
                : $"app.add_converter(\"{name}\", [](const domleaf::Value& value) {{ return value; }});";
        }

        Dictionary<string, string[]> captions = s_topics[topic];
        if (csharp)
        {
            IEnumerable<string> arms = captions.Select(pair =>
                $"    {Quote(pair.Key)} => {Quote(Translate(pair.Key, pair.Value, language))},");
            return $$"""
                application.AddConverter("{{name}}", value => value switch
                {
                {{string.Join("\n", arms)}}
                    _ => value
                });
                """;
        }

        IEnumerable<string> entries = captions.Select(pair =>
            $"        {{ {Quote(pair.Key)}, {Quote(Translate(pair.Key, pair.Value, language))} }},");
        return $$"""
            app.add_converter("{{name}}", [](const domleaf::Value& value) -> domleaf::Value {
                static const std::map<std::string, std::string> captions{
            {{string.Join("\n", entries)}}
                };
                if (const auto* text = std::get_if<std::string>(&value)) {
                    if (const auto found = captions.find(*text); found != captions.end()) {
                        return found->second;
                    }
                }
                return value;
            });
            """;
    }

    private static string ConverterName(string topic) => topic.ToLowerInvariant() + "Text";

    private static string Translate(string original, string[] translations, string language) => language switch
    {
        "ru" => original,
        "en" => translations[0],
        "zh-Hans" => translations[1],
        _ => throw new ArgumentOutOfRangeException(nameof(language), language, null)
    };

    private static string Quote(string text) =>
        $"\"{JsonEncodedText.Encode(text, JavaScriptEncoder.UnsafeRelaxedJsonEscaping)}\"";
}