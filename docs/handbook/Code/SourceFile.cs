namespace Domleaf.Handbook;

[BindableModel]
internal sealed record SourceToken(string Kind, string Text);

[BindableModel]
internal sealed record SourceLine(int Number, SourceToken[] Tokens);

[BindableModel]
internal sealed class SourceFile(string name, string text, string language)
{
    public string Name { get; } = name;
    public string Text { get; } = text;
    public string Language { get; } = language;
    public SourceLine[] Lines => field ??= SourceHighlighter.Highlight(Text, Language);
}