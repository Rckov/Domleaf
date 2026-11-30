using Domleaf.Windowing;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.Services;

internal class TopicSourceService : ITopicSourceService
{
    public TopicSources Load(Topic topic)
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
        SourceFile html = Read("Demo.html", directory + "Demo.html", "html");
        return new TopicSources(topic,
            Read("Model.cs", directory + "Model.cs", "cs"),
            Read("Model.hpp", directory + "Model.hpp", "cpp"),
            html,
            Read("Demos.css", stylesheet, "css"),
            ReadExcerpt(html.Text, topic));
    }

    private static SourceFile Read(string name, string path, string language)
    {
        return new(name, HandbookResources.Source(path), language);
    }

    private static string ReadExcerpt(string html, Topic topic)
    {
        string marker = topic.FragmentStart ?? throw new InvalidOperationException($"No example for {topic.Key}.");
        string[] lines = html.ReplaceLineEndings("\n").Split('\n');
        int start = Array.FindIndex(lines, line => line.TrimStart().StartsWith(marker, StringComparison.Ordinal));
        if (start < 0)
        {
            throw new InvalidDataException($"Missing '{marker}' in {topic.Key}/Demo.html.");
        }

        string tag = marker[1..].Split(' ')[0];
        string terminator = tag == "input" ? ">" : $"</{tag}>";
        int end = Array.FindIndex(lines, start, line => line.Contains(terminator, StringComparison.Ordinal));
        if (end < 0)
        {
            throw new InvalidDataException($"Incomplete <{tag}> in {topic.Key}/Demo.html.");
        }

        int indent = lines[start].Length - lines[start].TrimStart().Length;
        return string.Join("\n", lines[start..(end + 1)].Select(line => line.Length >= indent ? line[indent..] : ""));
    }
}