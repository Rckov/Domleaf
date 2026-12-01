using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Handbook.Localization;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal class TopicGroup(
    UiText ui,
    string key,
    string titleKey,
    Topic[] entries) : ObservableObject
{
    public string Key => key;
    public string Title => ui[titleKey];
    public Topic[] Entries => entries;

    internal void RefreshLanguage(UiText translations)
    {
        ui = translations;
        OnPropertyChanged(nameof(Title));
    }
}