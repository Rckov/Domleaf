using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed record SourceTab(string Value, string Label);

[BindableModel]
internal sealed class SourceWorkspaceViewModel : ObservableObject
{
    private readonly Dictionary<Topic, TopicSources> _sources = [];
    private TopicSources? _current;
    private string _markupTab = "fragment";

    internal SourceWorkspaceViewModel(SettingsViewModel preferences)
    {
        Preferences = preferences;
        MarkupTabs = CreateMarkupTabs();
    }

    public SettingsViewModel Preferences { get; }
    public SourceTab[] MarkupTabs { get; private set; }
    public SourceTab[] HostTabs { get; } = [new("cs", "C#"), new("cpp", "C++")];
    public bool IsDemo => _current?.Html is not null;
    public SourceFile? HostFile => Language == "cs" ? _current?.CSharp : _current?.Cpp;

    public SourceFile? MarkupFile => MarkupTab switch
    {
        "css" => _current?.Stylesheet,
        "html" => _current?.Html,
        _ => _current?.Fragment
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
            }
        }
    } = "cs";

    internal void Open(Topic topic)
    {
        if (!_sources.TryGetValue(topic, out TopicSources? sources))
        {
            sources = TopicSources.Load(topic);
            _sources.Add(topic, sources);
        }

        sources.Localize(Preferences);
        _current = sources;
        SetProperty(ref _markupTab, topic.Key == "Moire" ? "css" : "fragment", nameof(MarkupTab));
        OnPropertyChanged(nameof(IsDemo));
        OnPropertyChanged(nameof(MarkupFile));
        OnPropertyChanged(nameof(HostFile));
    }

    internal void RefreshLanguage()
    {
        _current?.Localize(Preferences);
        MarkupTabs = CreateMarkupTabs();
        OnPropertyChanged(nameof(MarkupTabs));
        OnPropertyChanged(nameof(MarkupFile));
    }

    private SourceTab[] CreateMarkupTabs() =>
        [new("fragment", Preferences.Ui["Fragment"]), new("html", "HTML"), new("css", "CSS")];
}