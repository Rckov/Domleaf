namespace Domleaf.Handbook;

[BindableModel]
internal sealed record SourceToken(string Kind, string Text);

[BindableModel]
internal sealed record SourceLine(int Number, SourceToken[] Tokens);

[BindableModel]
internal sealed class SourceFile(string name, string text, string language)
{
    private SourceLine[]? _lines;

    public string Name { get; } = name;
    public string Text { get; } = text;
    public string Language { get; } = language;
    public SourceLine[] Lines => _lines ??= SourceHighlighter.Highlight(Text, Language);
}