using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

internal sealed record TopicDefinition(
    string Key,
    string GroupKey,
    string Api,
    string Keywords,
    string? FragmentStart = null,
    Func<object>? CreateModel = null);

[BindableModel]
internal sealed class Topic(TopicDefinition definition, SettingsViewModel settings) : ObservableObject
{
    private readonly string _searchText = BuildSearchText(definition);

    internal TopicDefinition Definition => definition;
    internal string Tag => "demo-" + Key.ToLowerInvariant();
    public string Key => definition.Key;
    public string Api => definition.Api;
    public bool HasDemo => definition.CreateModel is not null;
    public string Group => settings.Ui[definition.GroupKey];
    public string Title => settings.Ui[$"{Key}.Title"];
    public string Instruction => settings.Ui[$"{Key}.Instruction"];
    public string Contract => settings.Ui[$"{Key}.Contract"];
    public string Difference => settings.Ui[$"{Key}.Difference"];

    internal bool Matches(string term) => _searchText.Contains(term, StringComparison.OrdinalIgnoreCase);
    internal void RefreshLanguage() => OnPropertyChanged(string.Empty);

    private static string BuildSearchText(TopicDefinition topic)
    {
        string[] textKeys =
        [
            topic.GroupKey, $"{topic.Key}.Title", $"{topic.Key}.Instruction",
            $"{topic.Key}.Contract", $"{topic.Key}.Difference"
        ];
        return $"{topic.Key} {topic.Api} {topic.Keywords} " + string.Join(" ", textKeys.SelectMany(UiText.AllTranslations));
    }

    internal string Excerpt(string html)
    {
        string marker = definition.FragmentStart ?? throw new InvalidOperationException($"No example for {Key}.");
        string[] lines = html.ReplaceLineEndings("\n").Split('\n');
        int start = Array.FindIndex(lines, line => line.TrimStart().StartsWith(marker, StringComparison.Ordinal));
        if (start < 0)
        {
            throw new InvalidDataException($"Missing '{marker}' in {Key}/Demo.html.");
        }

        string tag = marker[1..].Split(' ')[0];
        string terminator = tag == "input" ? ">" : $"</{tag}>";
        int end = Array.FindIndex(lines, start, line => line.Contains(terminator, StringComparison.Ordinal));
        if (end < 0)
        {
            throw new InvalidDataException($"Incomplete <{tag}> in {Key}/Demo.html.");
        }

        int indent = lines[start].Length - lines[start].TrimStart().Length;
        return string.Join("\n", lines[start..(end + 1)].Select(line => line.Length >= indent ? line[indent..] : ""));
    }
}

[BindableModel]
internal sealed class TopicGroup(SettingsViewModel settings, string key, string titleKey, Topic[] entries) : ObservableObject
{
    public string Key => key;
    public string Title => settings.Ui[titleKey];
    public Topic[] Entries => entries;

    internal void RefreshLanguage() => OnPropertyChanged(nameof(Title));
}