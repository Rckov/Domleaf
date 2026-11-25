using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed record SourceTab(string Value, string Label);

[BindableModel]
internal sealed class SourceWorkspaceViewModel : ObservableObject
{
    private TopicSources? _current;
    private SourceFile? _fragment;
    private string _markupTab = "fragment";

    internal SourceWorkspaceViewModel(SettingsViewModel preferences)
    {
        Preferences = preferences;
        MarkupTabs = CreateMarkupTabs();
    }

    public SettingsViewModel Preferences { get; }
    public ArticleGuide? Guide { get; private set; }
    public SourceTab[] MarkupTabs { get; private set; }
    public SourceTab[] HostTabs { get; } = [new("cs", "C#"), new("cpp", "C++")];
    public bool IsDemo => _current?.Html is not null;
    public SourceFile? HostFile => Language == "cs" ? _current?.CSharp : _current?.Cpp;

    public SourceFile? MarkupFile => MarkupTab switch
    {
        "css" => _current?.Stylesheet,
        "html" => _current?.Html,
        _ => _fragment
    };

    public string MarkupTab
    {
        get => _markupTab;
        set
        {
            if (value is not ("fragment" or "html" or "css"))
            {
                throw new ArgumentOutOfRangeException(nameof(value));
            }

            if (SetProperty(ref _markupTab, value))
            {
                OnPropertyChanged(nameof(MarkupFile));
            }
        }
    }

    public string Language
    {
        get;
        set
        {
            if (value is not ("cs" or "cpp"))
            {
                throw new ArgumentOutOfRangeException(nameof(value));
            }

            if (SetProperty(ref field, value))
            {
                OnPropertyChanged(nameof(HostFile));
                RefreshGuide();
            }
        }
    } = "cs";

    internal void Open(Topic topic)
    {
        _current = TopicSources.Load(topic);
        SetProperty(ref _markupTab, topic.Key == "Moire" ? "css" : "fragment", nameof(MarkupTab));
        RefreshArticle();
        OnPropertyChanged(nameof(IsDemo));
        OnPropertyChanged(nameof(HostFile));
    }

    internal void RefreshLanguage()
    {
        MarkupTabs = CreateMarkupTabs();
        OnPropertyChanged(nameof(MarkupTabs));
        RefreshArticle();
    }

    private void RefreshArticle()
    {
        _fragment = _current?.CreateFragment(Preferences.Ui);
        OnPropertyChanged(nameof(MarkupFile));
        RefreshGuide();
    }

    private void RefreshGuide()
    {
        Guide = _current is null ? null : new ArticleGuide(_current.Topic, Preferences.Ui, Preferences.Language, Language == "cs");
        OnPropertyChanged(nameof(Guide));
    }

    private SourceTab[] CreateMarkupTabs() =>
        [new("fragment", Preferences.Ui["Fragment"]), new("html", "HTML"), new("css", "CSS")];
}