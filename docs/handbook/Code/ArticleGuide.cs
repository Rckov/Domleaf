using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class ArticleGuide : ObservableObject
{
    private static readonly SourceFile s_cSharpFrame = new("Program.cs", "Chrome = WindowChrome.Custom,", "cs");
    private static readonly SourceFile s_cppFrame = new("main.cpp", """
        domleaf::WindowOptions options;
        options.title = "Domleaf App";
        options.width = 720;
        options.height = 480;
        options.chrome = domleaf::WindowChrome::custom;
        app.show("memory:/Views/MainView.html", std::make_shared<Greeting>(app), options);
        """, "cpp");

    private readonly SettingsViewModel _preferences;
    private readonly SourceWorkspaceViewModel _sources;
    private Topic? _topic;

    internal ArticleGuide(SettingsViewModel preferences, SourceWorkspaceViewModel sources)
    {
        _preferences = preferences;
        _sources = sources;
        FrameHtml = BuildFrameHtml();
        preferences.PropertyChanged += OnPreferencesChanged;
        sources.PropertyChanged += OnSourceChanged;
    }

    private UiText Ui => _preferences.Ui;
    private bool ShowCSharp => _sources.Language == "cs";

    public SourceFile FrameHtml { get; private set; }
    public SourceFile FrameHost => ShowCSharp ? s_cSharpFrame : s_cppFrame;

    public string Registration
    {
        get
        {
            if (_topic is not { HasDemo: true } topic)
            {
                return "";
            }

            if (ShowCSharp)
            {
                string arguments = topic.Key == "Dispatch" ? "application" : "";
                return $"application.AddComponent(\"{topic.Tag}\", _ => new Domleaf.Handbook.{topic.Key}Model({arguments}));";
            }

            return $$"""
                app.add_component("{{topic.Tag}}", [&app](const domleaf::Application::Attributes&) {
                    return std::make_shared<{{topic.Key}}Model>(app);
                });
                """;
        }
    }

    public string Markup => _topic is null ? "" : $"""
        <!-- {Ui["InsideHead"]} -->
        <link rel="stylesheet" href="Demos.css">
        <link rel="component" href="Demo.html">

        <!-- {Ui["InsideBody"]} -->
        <div class="demo">
            <{_topic.Tag}></{_topic.Tag}>
        </div>
        """;

    public string Setup
    {
        get
        {
            string hint = Ui["MarkupSetup"] + " " + Ui[ShowCSharp ? "CSharpSetup" : "CppSetup"];
            return ShowCSharp && _topic?.Key != "Focus" ? hint + " " + Ui["ToolkitSetup"] : hint;
        }
    }

    internal void Open(Topic topic)
    {
        _topic = topic;
        OnPropertyChanged(nameof(Registration));
        OnPropertyChanged(nameof(Markup));
        OnPropertyChanged(nameof(Setup));
    }

    private SourceFile BuildFrameHtml() => new("MainView.html", $"""
        <header style="display: flex; align-items: center">
            <span data-window-drag style="flex: 1; padding: 8px">Domleaf</span>
            <button data-window-action="minimize" aria-label="{Ui["Minimize"]}">−</button>
            <button data-window-action="maximize" aria-label="{Ui["Maximize"]}">□</button>
            <button data-window-action="close" aria-label="{Ui["Close"]}">×</button>
        </header>
        """, "html");

    private void OnPreferencesChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(SettingsViewModel.Language))
        {
            return;
        }

        FrameHtml = BuildFrameHtml();
        OnPropertyChanged(nameof(FrameHtml));
        OnPropertyChanged(nameof(Markup));
        OnPropertyChanged(nameof(Setup));
    }

    private void OnSourceChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(SourceWorkspaceViewModel.Language))
        {
            return;
        }

        OnPropertyChanged(nameof(Registration));
        OnPropertyChanged(nameof(Setup));
        OnPropertyChanged(nameof(FrameHost));
    }
}