using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;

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
    public SourceLine[] Lines => _lines ??= Highlight();

    private static readonly Regex HtmlTags = new(
        """<!--[\s\S]*?(?:-->|\z)|</?[!\p{L}][\w:.\-]*(?:"[^"]*(?:"|\z)|'[^']*(?:'|\z)|[^'"<>])*>?""",
        RegexOptions.NonBacktracking);
    private static readonly Regex TagTokens = new(
        """(?<string>"[^"]*(?:"|\z)|'[^']*(?:'|\z))|(?<word>[\w:.\-]+)|(?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])|(?<punctuation>[^\s])""");
    private static readonly Regex HostTokens = new(
        """(?<comment>//[^\r\n]*|/\*[\s\S]*?(?:\*/|\z))|(?<string>@"(?:""|[^"])*(?:"|\z)|"(?:\\[^\r\n]|[^"\\\r\n])*"?|'(?:\\[^\r\n]|[^'\\\r\n])*'?)|(?<number>\b\d[\w.]*)|(?<word>[\p{L}_]\w*)|(?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])|(?<punctuation>[^\s])""",
        RegexOptions.NonBacktracking);
    private static readonly Regex CssTokens = new(
        """(?<comment>/\*[\s\S]*?(?:\*/|\z))|(?<string>"(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?)|(?<number>\#[\da-fA-F]{3,8}\b|\d[\w.%]*)|(?<attribute>[\w-]+(?=\s*:))|(?<keyword>@[\w-]+)|(?<tag>[.#][\w-]+)|(?<word>[\w-]+)|(?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])|(?<punctuation>[^\s])""");

    private static readonly HashSet<string> Keywords = new(
        ("abstract as auto break case catch class const constexpr continue default delegate do else " +
         "enum event explicit extern false final for foreach get if include init inline interface " +
         "internal is namespace new noexcept null nullptr operator out override params partial pragma " +
         "private protected public readonly record ref required return sealed set sizeof static struct " +
         "switch template this throw true try typedef typename using var virtual void while").Split(' '));
    private static readonly HashSet<string> Types = new(
        ("bool byte char decimal double float int long object short string uint ulong unsigned ushort " +
         "int64_t size_t shared_ptr optional vector string_view").Split(' '));

    private SourceLine[] Highlight()
    {
        List<SourceLine> lines = [];
        List<SourceToken> tokens = [];

        void Add(string kind, int start, int length)
        {
            int end = start + length;
            while (start < end)
            {
                int newline = Text.AsSpan(start, end - start).IndexOfAny('\r', '\n');
                int count = newline < 0 ? end - start : newline;
                if (count > 0) tokens.Add(new SourceToken(kind, Text.Substring(start, count)));
                if (newline < 0) break;
                lines.Add(new SourceLine(lines.Count + 1, tokens.ToArray()));
                tokens.Clear();
                start += count;
                start += Text[start] == '\r' && start + 1 < end && Text[start + 1] == '\n' ? 2 : 1;
            }
        }

        if (Language == "html")
        {
            int position = 0;
            foreach (Match tag in HtmlTags.Matches(Text))
            {
                Add("plain", position, tag.Index - position);
                if (Text.AsSpan(tag.Index).StartsWith("<!--"))
                    Add("comment", tag.Index, tag.Length);
                else
                    ColorTokens(TagTokens, tag.Value, tag.Index, Add);
                position = tag.Index + tag.Length;
            }
            Add("plain", position, Text.Length - position);
        }
        else
        {
            ColorTokens(Language == "css" ? CssTokens : HostTokens, Text, 0, Add);
        }

        lines.Add(new SourceLine(lines.Count + 1, tokens.ToArray()));
        return lines.ToArray();
    }

    private static void ColorTokens(Regex lexer, string source, int offset, Action<string, int, int> add)
    {
        int position = 0;
        int cssDepth = 0;
        bool firstTagWord = true;
        foreach (Match match in lexer.Matches(source))
        {
            add("plain", offset + position, match.Index - position);
            string kind = "";
            foreach (Group group in match.Groups)
            {
                if (group.Success && group.Name != "0")
                {
                    kind = group.Name;
                    break;
                }
            }
            if (kind == "word")
            {
                string word = match.Value;
                if (lexer == TagTokens)
                {
                    kind = firstTagWord ? "tag" : "attribute";
                    firstTagWord = false;
                }
                else if (lexer == CssTokens)
                    kind = cssDepth == 0 ? "tag" : "plain";
                else if (Keywords.Contains(word))
                    kind = "keyword";
                else
                    kind = Types.Contains(word) || char.IsUpper(word[0]) ? "type" : "plain";
            }
            add(kind, offset + match.Index, match.Length);
            if (lexer == CssTokens && kind == "punctuation")
            {
                if (match.Value == "{") cssDepth++;
                if (match.Value == "}") cssDepth--;
            }
            position = match.Index + match.Length;
        }
        add("plain", offset + position, source.Length - position);
    }
}
