using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class Topic(
    SettingsViewModel settings, string key, string groupKey, string api, string keywords,
    string? fragmentStart = null, Func<object>? createModel = null) : ObservableObject
{
    private readonly string _searchText = $"{key} {api} {keywords} " + string.Join(" ",
        new[] { groupKey, $"{key}.Title", $"{key}.Instruction", $"{key}.Contract", $"{key}.Difference" }
            .SelectMany(UiText.AllTranslations));

    internal string GroupKey => groupKey;
    internal Func<object>? CreateModel => createModel;
    internal string Tag => "demo-" + Key.ToLowerInvariant();
    public string Key => key;
    public string Api => api;
    public bool HasDemo => CreateModel is not null;
    public string Group => settings.Ui[GroupKey];
    public string Title => settings.Ui[$"{Key}.Title"];
    public string Instruction => settings.Ui[$"{Key}.Instruction"];
    public string Contract => settings.Ui[$"{Key}.Contract"];
    public string Difference => settings.Ui[$"{Key}.Difference"];

    internal bool Matches(string term) => _searchText.Contains(term, StringComparison.OrdinalIgnoreCase);
    internal void RefreshLanguage() => OnPropertyChanged(string.Empty);

    internal string Excerpt(string html)
    {
        string marker = fragmentStart ?? throw new InvalidOperationException($"No example for {Key}.");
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