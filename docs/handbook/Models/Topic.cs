using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Handbook.Localization;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal class Topic(
    UiText ui,
    string key,
    string groupKey,
    string api,
    string keywords,
    string? fragmentStart = null) : ObservableObject
{
    private readonly string _searchText = $"{key} {api} {keywords} " + string.Join(" ",
        new[] { groupKey, $"{key}.Title", $"{key}.Instruction", $"{key}.Contract", $"{key}.Difference" }
            .SelectMany(UiText.AllTranslations));

    internal string GroupKey => groupKey;
    internal string? FragmentStart => fragmentStart;
    internal string Tag => "demo-" + Key.ToLowerInvariant();
    public string Key => key;
    public string Api => api;
    public bool HasDemo => FragmentStart is not null;
    public string Group => ui[GroupKey];
    public string Title => ui[$"{Key}.Title"];
    public string Instruction => ui[$"{Key}.Instruction"];
    public string Contract => ui[$"{Key}.Contract"];
    public string Difference => ui[$"{Key}.Difference"];

    internal bool Matches(string term)
    {
        return _searchText.Contains(term, StringComparison.OrdinalIgnoreCase);
    }

    internal void RefreshLanguage(UiText translations)
    {
        ui = translations;
        OnPropertyChanged(string.Empty);
    }
}