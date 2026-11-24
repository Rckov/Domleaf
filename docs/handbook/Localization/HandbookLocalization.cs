using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Domleaf.Handbook;

internal static class HandbookLocalization
{
    internal static IReadOnlyList<string> Languages { get; } = Array.AsReadOnly<string>(["ru", "en", "zh-Hans"]);
    private static readonly JsonElement Catalog =
        JsonSerializer.Deserialize<JsonElement>(HandbookResources.Source("Localization/Demos.json"));
    private static readonly Regex Definition = new("<component name=\"(?<tag>demo-[a-z]+)\"");
    private static readonly Regex Caption = new("""(?<=aria-label=")[^"]+(?=")|(?<=>)[^<>]+(?=<)""");
    private static readonly Regex QuotedLiteral = new("'([^']*)'");
    private static readonly Regex Cyrillic = new(@"\p{IsCyrillic}");

    internal static string Tag(string canonical, string language) => language switch
    {
        "ru" => canonical,
        "en" => canonical + "-en",
        "zh-Hans" => canonical + "-zh",
        _ => throw new ArgumentOutOfRangeException(nameof(language))
    };

    internal static string DemoHtml(string originalHtml, string language)
    {
        if (language == "ru") return originalHtml;
        string tag = Definition.Match(originalHtml).Groups["tag"].Value;
        var displays = new Dictionary<string, string>(StringComparer.Ordinal);
        if (Catalog.GetProperty("displayValues").TryGetProperty(tag, out var display))
        {
            foreach (var entry in display.GetProperty("paths").EnumerateArray())
            {
                string path = entry.GetString()!;
                var options = display.GetProperty("values").EnumerateObject().Select(option =>
                    $"{path} == '{option.Name}' ? '{option.Value.GetProperty(language).GetString()}' : ");
                displays.Add("{" + path + "}", "{" + string.Concat(options) + path + "}");
            }
        }
        string Translate(string text) => Catalog.GetProperty("captions").GetProperty(text).GetProperty(language).GetString()!;

        return Caption.Replace(originalHtml, match =>
        {
            string text = match.Value;
            string label = text.Trim();
            if (displays.TryGetValue(label, out string? expression))
                return text.Replace(label, expression, StringComparison.Ordinal);
            if (!Cyrillic.IsMatch(label)) return text;
            if (!label.StartsWith('{')) return text.Replace(label, Translate(label), StringComparison.Ordinal);
            return QuotedLiteral.Replace(text, literal => Cyrillic.IsMatch(literal.Groups[1].Value)
                ? $"'{Translate(literal.Groups[1].Value)}'" : literal.Value);
        });
    }
}

internal sealed class HandbookViewResources : IResourceProvider
{
    private static readonly Regex DemoLink = new("""<link rel="component" href="\.\./Examples/(?<key>[A-Za-z]+)/Demo\.html">""");
    private static readonly Regex Instance = new("""<(?<tag>demo-[a-z]+)(?<attributes>[^>]*)></\k<tag>>""");
    private static readonly Regex DemoPath = new(@"^Examples/(?<key>[A-Za-z]+)/(?<language>ru|en|zh-Hans)/Demo\.html$");
    private readonly EmbeddedResourceProvider _embedded = new(typeof(HandbookViewResources).Assembly);

    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        if (path == "Views/Handbook.html")
        {
            string html = DemoLink.Replace(HandbookResources.Source(path), match => string.Join("\n",
                HandbookLocalization.Languages.Select(lang => $"<link rel=\"component\" href=\"../Examples/{match.Groups["key"].Value}/{lang}/Demo.html\">")));
            html = Instance.Replace(html, match =>
            {
                string canonical = match.Groups["tag"].Value;
                return string.Concat(HandbookLocalization.Languages.Select(lang =>
                {
                    string tag = HandbookLocalization.Tag(canonical, lang);
                    return $"<template if=\"Language == '{lang}'\"><{tag}{match.Groups["attributes"].Value} data-demo=\"{canonical[5..]}\"></{tag}></template>";
                }));
            });
            content = Encoding.UTF8.GetBytes(html);
            return true;
        }
        var demo = DemoPath.Match(path);
        if (!demo.Success) return _embedded.TryLoad(path, out content);
        string key = demo.Groups["key"].Value;
        if (!_embedded.TryLoad($"Examples/{key}/Demo.html", out content)) return false;
        string language = demo.Groups["language"].Value;
        string canonical = "demo-" + key.ToLowerInvariant();
        string translated = HandbookLocalization.DemoHtml(Encoding.UTF8.GetString(content.Span), language);
        translated = translated.Replace($"<component name=\"{canonical}\"",
            $"<component name=\"{HandbookLocalization.Tag(canonical, language)}\"", StringComparison.Ordinal);
        content = Encoding.UTF8.GetBytes(translated);
        return true;
    }
}
