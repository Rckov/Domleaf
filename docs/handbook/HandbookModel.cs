using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class HandbookModel : INotifyPropertyChanged
{
    private string _query = "";
    private Topic? _current;
    private bool _showIndex;

    internal HandbookModel(Application app, HandbookPreferences preferences)
    {
        Preferences = preferences;
        FrameHtml = BuildFrameHtml();
        Sources = new SourceWorkspace(preferences);
        Topics = Topic.Catalog(app, preferences);
        Moire = Topics.Single(topic => topic.Key == "Moire");
        Groups = Topics.GroupBy(t => t.GroupKey).Select(g => new TopicGroup(preferences, g.Key, g.Key, g.ToArray())).ToArray();
        TopicGroup GalleryGroup(string key, string title, params string[] entries) =>
            new(preferences, key, title, entries.Select(id => Topics.Single(topic => topic.Key == id)).ToArray());
        GalleryGroups =
        [
            GalleryGroup("selection", "Выбор и навигация", "Tree", "Tabs", "Selection"),
            GalleryGroup("input", "Ввод данных", "Input", "Condition"),
            GalleryGroup("actions", "Действия", "Command", "Focus", "Dispatch")
        ];
        GallerySection = GalleryGroups[0].Key;
        Results = Topics;
        Sources.PropertyChanged += (_, args) =>
        {
            if (args.PropertyName == nameof(SourceWorkspace.Language))
                Notify(nameof(UseInApp), nameof(SetupHint), nameof(FrameHost));
        };
        Preferences.PropertyChanged += (_, args) =>
        {
            if (args.PropertyName == nameof(HandbookPreferences.Language))
            {
                FrameHtml = BuildFrameHtml();
                foreach (var topic in Topics) topic.RefreshLanguage();
                foreach (var group in Groups.Concat(GalleryGroups)) group.RefreshLanguage();
                Sources.RefreshLanguage();
                Notify(nameof(Language), nameof(BackLabel), nameof(SetupHint), nameof(IncludeInPage));
                Notify(nameof(FrameTitle), nameof(FrameGuide), nameof(FrameHtml));
            }
            if (args.PropertyName == nameof(HandbookPreferences.Theme)) Notify(nameof(Theme));
        };
    }

    public event PropertyChangedEventHandler? PropertyChanged;
    internal event Action? PageChanged;
    internal SourceWorkspace Sources { get; }
    public HandbookPreferences Preferences { get; }
    public string Language => Preferences.Language;
    public string Theme => Preferences.Theme;
    public bool Settings { get; private set; }
    public Topic[] Topics { get; }
    public Topic Moire { get; }
    public TopicGroup[] Groups { get; }
    public TopicGroup[] GalleryGroups { get; }
    public string GallerySection { get; set; }
    public Topic[] Results { get; private set; }
    public Topic? Current => Settings ? null : _current;
    public string Key => Current?.Key ?? "";
    private bool HasQuery => !string.IsNullOrWhiteSpace(Query);
    public bool Home => !Settings && _current is null && !HasQuery && !_showIndex;
    public bool Index => !Settings && _current is null && !HasQuery && _showIndex;
    public bool Searching => !Settings && _current is null && HasQuery;
    public bool NoResults => Results.Length == 0;
    public bool IsDemo => Current?.CreateModel is not null;
    public string BackLabel => Preferences.Translate(Settings && _current is not null ? "К статье" :
        HasQuery ? "К результатам поиска" : _showIndex ? "К указателю" : "В галерею");
    public string Problem { get; private set; } = "";
    public string FrameTitle => Preferences.Translate("Рамка этого окна");
    public string FrameGuide => Preferences.Translate(
        "Перед показом окна включите собственную рамку. В C# добавьте строку в инициализатор Window. В C++ замените вызов app.show в шаблоне фрагментом ниже. В начало body добавьте строку заголовка. За область data-window-drag можно тянуть окно, а двойной щелчок разворачивает его или возвращает прежний размер. Поместите поиск, меню и кнопки рядом с этой областью: нажатие внутри неё начинает перетаскивание. Кнопки data-window-action выполняют действия minimize, maximize и close.");
    public SourceFile FrameHtml { get; private set; }
    private SourceFile BuildFrameHtml() => new("MainView.html", $"""
        <header style="display: flex; align-items: center">
            <span data-window-drag style="flex: 1; padding: 8px">Domleaf</span>
            <button data-window-action="minimize" aria-label="{Preferences.Translate("Свернуть")}">−</button>
            <button data-window-action="maximize" aria-label="{Preferences.Translate("Развернуть или восстановить")}">□</button>
            <button data-window-action="close" aria-label="{Preferences.Translate("Закрыть окно")}">×</button>
        </header>
        """, "html");
    public SourceFile FrameHost => Sources.Language == "cs" ? CSharpFrame : CppFrame;
    private static readonly SourceFile CSharpFrame = new("Program.cs", "Chrome = WindowChrome.Custom,", "cs");
    private static readonly SourceFile CppFrame = new("main.cpp", """
            domleaf::WindowOptions options;
            options.title = "Domleaf App";
            options.width = 720;
            options.height = 480;
            options.chrome = domleaf::WindowChrome::custom;
            app.show("memory:/Views/MainView.html", std::make_shared<Greeting>(app), options);
            """, "cpp");
    public string UseInApp => _current is { CreateModel: not null } topic
        ? Sources.Language == "cs"
            ? $"application.AddComponent(\"{topic.Tag}\", _ => new Domleaf.Handbook.{topic.Key}Model({(topic.Key == "Dispatch" ? "application" : "")}));"
            : $"app.add_component(\"{topic.Tag}\", [&app](const domleaf::Application::Attributes&) {{\n    return std::make_shared<{topic.Key}Model>(app);\n}});"
        : "";
    public string IncludeInPage => _current is { } topic
        ? $"""
           <!-- {Preferences.Translate("Внутри head")} -->
           <link rel="stylesheet" href="Demos.css">
           <link rel="component" href="Demo.html">

           <!-- {Preferences.Translate("Внутри body")} -->
           <div class="demo">
               <{topic.Tag}></{topic.Tag}>
           </div>
           """
        : "";
    public string SetupHint => Preferences.Translate("Сохраните Demo.html и Demos.css в Views. В MainView.html поместите обе ссылки в head, а контейнер с классом demo — в body.") +
        " " + Preferences.Translate(Sources.Language == "cs"
            ? "Шаблон C# встроит оба файла. Сохраните модель в проекте и добавьте регистрацию перед application.Show в Program.cs."
            : "Рядом с main.cpp сохраните Model.hpp и подключите его директивой #include \"Model.hpp\". В wWinMain добавьте регистрацию перед app.show. В views.rc поместите отдельными строками Views/Demo.html RCDATA \"Views/Demo.html\" и Views/Demos.css RCDATA \"Views/Demos.css\".");

    public string Query
    {
        get => _query;
        set
        {
            if (_query == value) return;
            Settings = false;
            _query = value;
            Results = HasQuery ? Topics.Where(t => t.Matches(value)).ToArray() : Topics;
            _current = null;
            ChangedPage();
        }
    }

    public Action<object?> Open => item =>
    {
        if (item is not Topic topic) return;
        OpenTopic(topic);
    };
    public Action<DomEvent> ActivateButton => e =>
    {
        if (!Keyboard.Activate(e)) return;
        if (e.Parameter is Topic topic) OpenTopic(topic);
        else if (e.Parameter is Action navigate) navigate();
    };
    public Action<DomEvent> ActivateWindowButton => WindowKeys.Activate;
    public Action OpenPalette => () => OpenTopic(Topics.First(topic => topic.Key == "Palette"));
    public Action ShowSettings => () =>
    {
        if (Settings) return;
        Settings = true;
        ChangedPage();
    };
    public Action Overview => () => ShowCatalog(false);
    public Action ShowIndex => () => ShowCatalog(true);
    public Action Back => () =>
    {
        if (Settings) Settings = false;
        else _current = null;
        ChangedPage();
    };

    private void ShowCatalog(bool index)
    {
        Settings = false;
        _showIndex = index;
        _query = "";
        Results = Topics;
        _current = null;
        ChangedPage();
    }

    private void OpenTopic(Topic topic)
    {
        Settings = false;
        Sources.Open(topic);
        _current = topic;
        ChangedPage();
    }

    private void ChangedPage()
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(null));
        PageChanged?.Invoke();
    }

    internal void ReportProblem(string message)
    {
        Problem = message;
        Notify(nameof(Problem));
    }

    private void Notify(params string[] names)
    {
        foreach (string name in names) PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
    }
}
