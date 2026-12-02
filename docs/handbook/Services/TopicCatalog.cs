using System.Text.Json;
using System.Text;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services;

internal class TopicCatalog
{
    private static readonly Lazy<ApiGroup[]> s_csharp = new(() => LoadApi("cs", "CSharp"));
    private static readonly Lazy<ApiGroup[]> s_cpp = new(() => LoadApi("cpp", "Cpp"));

    internal static ApiGroup[] ApiGroups(string sdk) => sdk == "cs" ? s_csharp.Value : s_cpp.Value;

    private static ApiGroup[] LoadApi(string sdk, string language)
    {
        string json = HandbookResources.Source($"Localization/{language}Api.json");
        var groups = JsonSerializer.Deserialize(json, HandbookJsonContext.Default.ApiGroups)
            ?? throw new InvalidDataException($"Empty {language} reference.");
        return [.. groups.OrderBy(pair => pair.Key, StringComparer.Ordinal)
            .Select(pair => new ApiGroup(pair.Key, sdk, pair.Value))];
    }

    private readonly UiText _ui;
    private Dictionary<string, string>? _searchText;

    internal TopicCatalog(UiText ui)
    {
        _ui = ui;
        string[] keys = ["first", "windows", "views", "binding", "commands", "diagnostics"];
        Topics = [.. keys.Select(key => new Topic(key, ui[$"{key}.Title"], ui[$"{key}.Description"]))];
        Fundamentals = [.. Topics.Where(topic => topic.Key is "windows" or "views" or "binding" or "commands")];
    }

    internal Topic[] Topics { get; }
    internal Topic[] Fundamentals { get; }

    internal Topic[] Search(string query)
    {
        if (string.IsNullOrWhiteSpace(query))
        {
            return Topics;
        }

        _searchText ??= Topics.ToDictionary(topic => topic.Key, BuildSearchText);
        string[] terms = query.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        return [.. Topics.Where(topic => terms.All(term =>
            _searchText[topic.Key].Contains(term, StringComparison.OrdinalIgnoreCase)))];
    }

    private string BuildSearchText(Topic topic)
    {
        StringBuilder text = new();
        text.AppendLine(topic.Title).AppendLine(topic.Description);
        foreach (bool csharp in new[] { true, false })
        {
            foreach (ArticleSection section in ArticleGuide.Create(topic.Key, _ui, csharp))
            {
                text.AppendLine(section.Heading).AppendLine(section.Text).AppendLine(section.File?.Text);
            }
        }

        return text.ToString();
    }
}