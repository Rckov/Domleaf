using System.Text.Json;
using System.Text.RegularExpressions;

namespace Domleaf.Handbook;

internal static class HandbookLocalization
{
    internal sealed record DemoCatalog(
        Dictionary<string, Dictionary<string, string>> Captions,
        Dictionary<string, DisplayValues> DisplayValues);

    internal sealed record DisplayValues(string[] Paths, Dictionary<string, Dictionary<string, string>> Values);

    private static readonly DemoCatalog s_catalog = JsonSerializer.Deserialize(
        HandbookResources.Source("Localization/Demos.json"), HandbookJsonContext.Default.DemoCatalog)
        ?? throw new InvalidDataException("The demo translation catalog is empty.");

    private static readonly Regex s_componentTag = new("""(?<=<component name=")demo-[a-z]+(?=")""");
    private static readonly Regex s_caption = new("""(?<=aria-label=")[^"]+(?=")|(?<=>)[^<>]+(?=<)""");
    private static readonly Regex s_quotedLiteral = new("'([^']*)'");
    private static readonly Regex s_cyrillic = new(@"\p{IsCyrillic}");

    internal static IReadOnlyList<string> Languages { get; } = ["ru", "en", "zh-Hans"];

    internal static string Tag(string canonical, string language) => language switch
    {
        "ru" => canonical,
        "en" => canonical + "-en",
        "zh-Hans" => canonical + "-zh",
        _ => throw new ArgumentOutOfRangeException(nameof(language))
    };

    internal static string DemoHtml(string originalHtml, string language)
    {
        if (language == "ru")
        {
            return originalHtml;
        }

        string tag = s_componentTag.Match(originalHtml).Value;
        s_catalog.DisplayValues.TryGetValue(tag, out DisplayValues? display);
        return s_caption.Replace(originalHtml, match =>
        {
            string label = match.Value.Trim();
            if (label.Length == 0)
            {
                return match.Value;
            }

            string translated = label.StartsWith('{') && label.EndsWith('}')
                ? TranslateExpression(label, display, language)
                : TranslateCaption(label, language);
            return match.Value.Replace(label, translated, StringComparison.Ordinal);
        });
    }

    internal static string ComponentHtml(string originalHtml, string language) =>
        s_componentTag.Replace(DemoHtml(originalHtml, language), match => Tag(match.Value, language), 1);

    private static string TranslateExpression(string label, DisplayValues? display, string language)
    {
        string path = label[1..^1];
        if (display is not null && display.Paths.Contains(path))
        {
            IEnumerable<string> choices = display.Values.Select(option => $"{path} == '{option.Key}' ? '{option.Value[language]}' : ");
            return "{" + string.Concat(choices) + path + "}";
        }

        return s_quotedLiteral.Replace(label, match => $"'{TranslateCaption(match.Groups[1].Value, language)}'");
    }

    private static string TranslateCaption(string text, string language) =>
        s_cyrillic.IsMatch(text) ? s_catalog.Captions[text][language] : text;
}