using System.Text.Json;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services;

internal class TopicCatalog
{
    private static readonly Dictionary<string, Lazy<ApiGroup[]>> s_api = new()
    {
        ["cs"] = new(() => LoadApi("cs", "CSharp")),
        ["cpp"] = new(() => LoadApi("cpp", "Cpp")),
        ["py"] = new(() => LoadApi("py", "Python")),
        ["java"] = new(() => LoadApi("java", "Java"))
    };

    internal static IEnumerable<string> Sdks => s_api.Keys;
    internal static ApiGroup[] ApiGroups(string sdk) => s_api[sdk].Value;

    private static ApiGroup[] LoadApi(string sdk, string language)
    {
        string json = HandbookResources.Source($"Localization/{language}Api.json");
        var groups = JsonSerializer.Deserialize(json, HandbookJsonContext.Default.ApiGroups)
            ?? throw new InvalidDataException($"Empty {language} reference.");
        return [.. groups.OrderBy(pair => pair.Key, StringComparer.Ordinal)
            .Select(pair => new ApiGroup(pair.Key, sdk, pair.Value))];
    }

    private readonly UiText _ui;
    private Dictionary<Topic, string>? _searchText;

    internal TopicCatalog(UiText ui)
    {
        _ui = ui;
        Markup = new("markup", ui["markup.Title"], ui["markup.Description"]);
        string[] keys = ["first", "binding", "commands"];
        Topics = [.. keys.Select(key => new Topic(key, ui[$"{key}.Title"], ui[$"{key}.Description"]))];
        OverviewGroups = [Topics, [Markup, new Topic("api", ui["ApiIndex"], ui["ApiDescription"])]];
    }

    internal Topic Markup
    {
        get;
    }
    internal Topic[] Topics
    {
        get;
    }
    internal Topic[][] OverviewGroups
    {
        get;
    }

    internal Topic[] Search(string query)
    {
        if (string.IsNullOrWhiteSpace(query))
        {
            return Topics;
        }

        _searchText ??= Topics.Append(Markup).ToDictionary(topic => topic, BuildSearchText);
        string[] terms = query.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        return [.. _searchText.Where(entry => terms.All(term =>
            entry.Value.Contains(term, StringComparison.OrdinalIgnoreCase))).Select(entry => entry.Key)];
    }

    private string BuildSearchText(Topic topic)
    {
        var title = $"{topic.Title} {topic.Description}";
        var sections = ArticleGuide.Create(topic.Key, _ui, "cs");
        return string.Join(' ', sections.Select(section => topic == Markup
            ? $"{section.Heading} {section.Text} {section.Source?.Text}"
            : $"{section.Heading} {section.Text}")
            .Prepend(title));
    }
}