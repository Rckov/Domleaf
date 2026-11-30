using Domleaf.Binding;
namespace Domleaf.Handbook.Models;

[BindableModel]
internal record SourceToken(string Kind, string Text);

[BindableModel]
internal record SourceLine(int Number, SourceToken[] Tokens);

[BindableModel]
internal class SourceFile(string name, string text, string language)
{
    public string Name { get; } = name;
    public string Text { get; } = text;
    public string Language { get; } = language;
    public SourceLine[] Lines => field ??= SourceHighlighter.Highlight(Text, Language);
}