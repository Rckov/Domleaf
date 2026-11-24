using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class SourceWorkspace(HandbookPreferences preferences) : INotifyPropertyChanged
{
    private sealed record TopicFiles(Topic Topic, SourceFile CSharp, SourceFile Cpp, string? OriginalHtml = null,
                                     SourceFile? Stylesheet = null)
    {
        private string? _locale;
        internal SourceFile? Fragment { get; private set; }
        internal SourceFile? Html { get; private set; }

        internal void Localize(HandbookPreferences preferences)
        {
            if (OriginalHtml is null || _locale == preferences.Language) return;
            string html = HandbookLocalization.DemoHtml(OriginalHtml, preferences.Language);
            Html = new SourceFile("Demo.html", html, "html");
            Fragment = new SourceFile("Demo.html · " + preferences.Translate("фрагмент"), Topic.Excerpt(html), "html");
            _locale = preferences.Language;
        }
    }

    private readonly Dictionary<Topic, TopicFiles> _topics = [];
    private TopicFiles? _current;
    private SourceFile? _sharedStylesheet;
    private string _markupTab = "fragment";
    private string _language = "cs";

    public event PropertyChangedEventHandler? PropertyChanged;
    public HandbookPreferences Preferences => preferences;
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
            if (_markupTab == value) return;
            if (value is not ("fragment" or "html" or "css")) throw new ArgumentOutOfRangeException(nameof(value));
            _markupTab = value;
            Notify(nameof(MarkupTab));
            Notify(nameof(MarkupFile));
        }
    }

    public string Language
    {
        get => _language;
        set
        {
            if (_language == value) return;
            if (value is not ("cs" or "cpp")) throw new ArgumentOutOfRangeException(nameof(value));
            _language = value;
            Notify(nameof(Language));
            Notify(nameof(HostFile));
        }
    }

    public void Open(Topic topic)
    {
        if (!_topics.TryGetValue(topic, out var files))
        {
            files = LoadTopic(topic);
            _topics.Add(topic, files);
        }
        _current = files;
        files.Localize(preferences);
        _markupTab = topic.Key == "Moire" ? "css" : "fragment";
        Notify(nameof(IsDemo));
        Notify(nameof(MarkupTab));
        Notify(nameof(MarkupFile));
        Notify(nameof(HostFile));
    }

    internal void RefreshLanguage()
    {
        if (_current is null) return;
        _current.Localize(preferences);
        Notify(nameof(MarkupFile));
    }

    private TopicFiles LoadTopic(Topic topic)
    {
        if (topic.CreateModel is null)
        {
            return topic.Key switch
            {
                "Window" => new(topic, Read("Program.cs", "Startup.cs.txt", "cs"),
                                Read("main.cpp", "Startup.cpp.txt", "cpp")),
                "Resources" => new(topic, Read("StarterApp.1.csproj", "Resources.csproj.txt", "html"),
                                   Read("views.rc", "Resources.rc.txt", "cpp")),
                _ => throw new InvalidDataException($"Отсутствуют исходники темы {topic.Key}.")
            };
        }

        string path = $"Examples/{topic.Key}/";
        var stylesheet = topic.Key is "Palette" or "Moire"
            ? Read("Demos.css", path + "Demos.css", "css")
            : (_sharedStylesheet ??= Read("Demos.css", "Views/Demos.css", "css"));
        return new(topic, Read("Model.cs", path + "Model.cs", "cs"),
                   Read("Model.hpp", path + "Model.hpp", "cpp"),
                   HandbookResources.Source(path + "Demo.html"), stylesheet);
    }

    private static SourceFile Read(string name, string path, string language) =>
        new(name, HandbookResources.Source(path), language);

    private void Notify(string name) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}
