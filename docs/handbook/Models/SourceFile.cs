using Domleaf.Binding;
namespace Domleaf.Handbook.Models;

[BindableModel]
internal record SourceToken(string Kind, string Text);

[BindableModel]
internal record SourceLine(int Number, SourceToken[] Tokens);

[BindableModel]
internal class SourceFile(string name, string text, string language)
{
    internal static SourceFile ForSdk(string sdk, string section)
    {
        string path = sdk switch
        {
            "cs" when section is "Startup" or "OpenWindow" or "Question" => "Program.cs",
            "cs" => "ViewModels/HandbookViewModel.cs",
            "cpp" => "Examples/SDK/Guide.cpp",
            "py" => "Examples/SDK/guide.py",
            "java" => "Examples/SDK/Guide.java",
            _ => throw new ArgumentOutOfRangeException(nameof(sdk))
        };
        return Excerpt(path, section);
    }

    internal static SourceFile Excerpt(string path, string section)
    {
        string language = Path.GetExtension(path)[1..];
        var (start, end) = language switch
        {
            "html" => ($"<!-- sample: {section} -->", "<!-- end sample -->"),
            "cs" => ($"#region {section}", "#endregion"),
            "py" => ($"# sample: {section}", "# end sample"),
            "cpp" or "java" => ($"// sample: {section}", "// end sample"),
            _ => throw new ArgumentException("Unsupported source language.", nameof(path))
        };
        string[] lines = HandbookResources.Source(path).ReplaceLineEndings("\n").Split('\n');
        int first = Array.FindIndex(lines, line => line.Trim() == start);
        int last = Array.FindIndex(lines, first + 1, line => line.Trim() == end);
        if (first < 0 || last <= first + 1)
        {
            throw new InvalidDataException($"Missing source section {section} in {path}.");
        }

        var body = lines[(first + 1)..last];
        int indent = body.Where(line => line.Length > 0).Min(line => line.Length - line.TrimStart().Length);
        return new(Path.GetFileName(path), string.Join('\n', body.Select(line => line.Length > indent ? line[indent..] : "")), language);
    }

    public string Name { get; } = name;
    public string Text { get; } = text;
    public string Language { get; } = language;
    public SourceLine[] Lines => field ??= SourceHighlighter.Highlight(Text, Language);
}