namespace Domleaf.Handbook;

[BindableModel]
internal sealed class ArticleGuide(Topic topic, UiText ui, string language, bool csharp)
{
    private static readonly SourceFile s_cSharpFrame = new("Program.cs", "Chrome = WindowChrome.Custom,", "cs");
    private static readonly SourceFile s_cppFrame = new("main.cpp", ".chrome = domleaf::WindowChrome::custom,", "cpp");

    public SourceFile FrameHost => csharp ? s_cSharpFrame : s_cppFrame;
    public SourceFile FrameHtml => field ??= new("MainView.html", $"""
        <header style="display: flex; align-items: center">
            <span data-window-drag style="flex: 1; padding: 8px">Domleaf</span>
            <button data-window-action="minimize" aria-label="{ui["Minimize"]}">−</button>
            <button data-window-action="maximize" aria-label="{ui["Maximize"]}">□</button>
            <button data-window-action="close" aria-label="{ui["Close"]}">×</button>
        </header>
        """, "html");

    public string Registration
    {
        get
        {
            if (!topic.HasDemo)
            {
                return "";
            }

            string constructorArgument = topic.Key == "Dispatch" ? "application" : "";
            string component = csharp
                ? $"application.AddComponent(\"{topic.Tag}\", _ => new Domleaf.Handbook.{topic.Key}Model({constructorArgument}));"
                : $$"""
                    app.add_component("{{topic.Tag}}", [&app](const domleaf::Application::Attributes&) {
                        return std::make_shared<{{topic.Key}}Model>(app);
                    });
                    """;
            string converter = DemoCaptions.Registration(topic.Key, language, csharp);
            return $"{component}\n\n{converter}";
        }
    }

    public string Markup => $"""
        <!-- {ui["InsideHead"]} -->
        <link rel="stylesheet" href="Demos.css">
        <link rel="component" href="Demo.html">

        <!-- {ui["InsideBody"]} -->
        <div class="demo">
            <{topic.Tag}></{topic.Tag}>
        </div>
        """;

    public string Setup
    {
        get
        {
            string hint = $"{ui["MarkupSetup"]} {ui[csharp ? "CSharpSetup" : "CppSetup"]}";
            return csharp && topic.Key != "Focus" ? $"{hint} {ui["ToolkitSetup"]}" : hint;
        }
    }
}