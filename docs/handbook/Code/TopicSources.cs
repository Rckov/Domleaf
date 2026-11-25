namespace Domleaf.Handbook;

internal sealed record TopicSources(
    Topic Topic,
    SourceFile CSharp,
    SourceFile Cpp,
    SourceFile? Html = null,
    SourceFile? Stylesheet = null)
{
    internal SourceFile? CreateFragment(UiText ui) => Html is null
        ? null
        : new SourceFile($"Demo.html · {ui["ExcerptSuffix"]}", Topic.Excerpt(Html.Text), "html");

    internal static TopicSources Load(Topic topic)
    {
        if (!topic.HasDemo)
        {
            return topic.Key switch
            {
                "Window" => new(topic,
                    Read("Program.cs", "Startup.cs.txt", "cs"),
                    Read("main.cpp", "Startup.cpp.txt", "cpp")),
                "Resources" => new(topic,
                    Read("StarterApp.1.csproj", "Resources.csproj.txt", "html"),
                    Read("views.rc", "Resources.rc.txt", "cpp")),
                _ => throw new InvalidDataException($"Unknown reference topic '{topic.Key}'.")
            };
        }

        string directory = $"Examples/{topic.Key}/";
        string stylesheet = topic.Key is "Palette" or "Moire" ? directory + "Demos.css" : "Views/Demos.css";
        return new TopicSources(topic,
            Read("Model.cs", directory + "Model.cs", "cs"),
            Read("Model.hpp", directory + "Model.hpp", "cpp"),
            Read("Demo.html", directory + "Demo.html", "html"),
            Read("Demos.css", stylesheet, "css"));
    }

    private static SourceFile Read(string name, string path, string language) =>
        new(name, HandbookResources.Source(path), language);
}