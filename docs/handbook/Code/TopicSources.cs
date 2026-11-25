namespace Domleaf.Handbook;

internal sealed class TopicSources
{
    private static readonly Lazy<SourceFile> s_sharedStylesheet = new(() =>
        Read("Demos.css", "Views/Demos.css", "css"));

    private readonly Topic _topic;
    private readonly string? _originalHtml;
    private string? _language;

    private TopicSources(Topic topic, SourceFile csharp, SourceFile cpp,
                         string? originalHtml = null, SourceFile? stylesheet = null)
    {
        _topic = topic;
        _originalHtml = originalHtml;
        CSharp = csharp;
        Cpp = cpp;
        Stylesheet = stylesheet;
    }

    internal SourceFile CSharp { get; }
    internal SourceFile Cpp { get; }
    internal SourceFile? Stylesheet { get; }
    internal SourceFile? Fragment { get; private set; }
    internal SourceFile? Html { get; private set; }

    internal void Localize(SettingsViewModel preferences)
    {
        if (_originalHtml is null || _language == preferences.Language)
        {
            return;
        }

        string html = HandbookLocalization.DemoHtml(_originalHtml, preferences.Language);
        Html = new SourceFile("Demo.html", html, "html");
        Fragment = new SourceFile($"Demo.html · {preferences.Ui["ExcerptSuffix"]}", _topic.Excerpt(html), "html");
        _language = preferences.Language;
    }

    internal static TopicSources Load(Topic topic)
    {
        if (!topic.HasDemo)
        {
            return topic.Key switch
            {
                "Window" => new TopicSources(topic,
                    Read("Program.cs", "Startup.cs.txt", "cs"),
                    Read("main.cpp", "Startup.cpp.txt", "cpp")),
                "Resources" => new TopicSources(topic,
                    Read("StarterApp.1.csproj", "Resources.csproj.txt", "html"),
                    Read("views.rc", "Resources.rc.txt", "cpp")),
                _ => throw new InvalidDataException($"Unknown reference topic '{topic.Key}'.")
            };
        }

        string path = $"Examples/{topic.Key}/";
        SourceFile stylesheet = topic.Key is "Palette" or "Moire"
            ? Read("Demos.css", path + "Demos.css", "css")
            : s_sharedStylesheet.Value;

        return new TopicSources(topic,
            Read("Model.cs", path + "Model.cs", "cs"),
            Read("Model.hpp", path + "Model.hpp", "cpp"),
            HandbookResources.Source(path + "Demo.html"),
            stylesheet);
    }

    private static SourceFile Read(string name, string path, string language) =>
        new(name, HandbookResources.Source(path), language);
}