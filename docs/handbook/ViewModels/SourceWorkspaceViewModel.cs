using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal record SourceTab(string Value, string Label, SourceFile File);

[BindableModel]
internal partial class SourceWorkspaceViewModel(SettingsViewModel preferences, ITopicSourceService sources) : ObservableObject
{
    private TopicSources? _current;

    public UiText Ui => preferences.Ui;
    public bool HasMarkup => MarkupTabs.Length > 0;

    [ObservableProperty]
    public partial ArticleGuide? Guide { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasMarkup))]
    public partial SourceTab[] MarkupTabs { get; private set; } = [];

    [ObservableProperty]
    public partial SourceTab[] HostTabs { get; private set; } = [];

    [ObservableProperty]
    public partial string MarkupTab { get; set; } = "fragment";

    [ObservableProperty]
    public partial string Language { get; set; } = "cs";

    partial void OnMarkupTabChanging(string value)
    {
        if (value is not ("fragment" or "html" or "css"))
        {
            throw new ArgumentOutOfRangeException(nameof(value));
        }
    }

    partial void OnLanguageChanging(string value)
    {
        if (value is not ("cs" or "cpp"))
        {
            throw new ArgumentOutOfRangeException(nameof(value));
        }
    }

    partial void OnLanguageChanged(string value)
    {
        RefreshGuide();
    }

    internal void Open(Topic topic)
    {
        _current = sources.Load(topic);
        HostTabs = [new("cs", "C#", _current.CSharp), new("cpp", "C++", _current.Cpp)];
        MarkupTab = topic.Key == "Moire" ? "css" : "fragment";
        RefreshContent();
    }

    internal void RefreshLanguage()
    {
        OnPropertyChanged(nameof(Ui));
        RefreshContent();
    }

    private void RefreshContent()
    {
        if (_current is { Html: { } html, Stylesheet: { } css, Excerpt: { } excerpt })
        {
            SourceFile fragment = new($"Demo.html · {Ui["ExcerptSuffix"]}", excerpt, "html");
            MarkupTabs = [new("fragment", Ui["Fragment"], fragment), new("html", "HTML", html), new("css", "CSS", css)];
        }
        else
        {
            MarkupTabs = [];
        }
        RefreshGuide();
    }

    private void RefreshGuide()
    {
        Guide = _current is null
        ? null : new ArticleGuide(_current.Topic, Ui, preferences.Language, Language == "cs");
    }
}