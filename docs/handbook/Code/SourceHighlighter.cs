using System.Text.RegularExpressions;

namespace Domleaf.Handbook;

internal static class SourceHighlighter
{
    private static readonly Regex HtmlTags = new(
        """<!--[\s\S]*?(?:-->|\z)|</?[!\p{L}][\w:.\-]*(?:"[^"]*(?:"|\z)|'[^']*(?:'|\z)|[^'"<>])*>?""",
        RegexOptions.NonBacktracking);

    private static readonly Regex TagTokens = new(
        """
          (?<string>"[^"]*(?:"|\z)|'[^']*(?:'|\z))
        | (?<word>[\w:.\-]+)
        | (?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])
        | (?<punctuation>[^\s])
        """,
        RegexOptions.IgnorePatternWhitespace);

    private static readonly Regex HostTokens = new(
        """
          (?<comment>//[^\r\n]*|/\*[\s\S]*?(?:\*/|\z))
        | (?<string>@"(?:""|[^"])*(?:"|\z)|"(?:\\[^\r\n]|[^"\\\r\n])*"?|'(?:\\[^\r\n]|[^'\\\r\n])*'?)
        | (?<number>\b\d[\w.]*)
        | (?<word>[\p{L}_]\w*)
        | (?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])
        | (?<punctuation>[^\s])
        """,
        RegexOptions.IgnorePatternWhitespace | RegexOptions.NonBacktracking);

    private static readonly Regex CssTokens = new(
        """
          (?<comment>/\*[\s\S]*?(?:\*/|\z))
        | (?<string>"(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?)
        | (?<number>\#[\da-fA-F]{3,8}\b|\d[\w.%]*)
        | (?<attribute>[\w-]+(?=\s*:))
        | (?<keyword>@[\w-]+)
        | (?<tag>[.#][\w-]+)
        | (?<word>[\w-]+)
        | (?<plain>[\uD800-\uDBFF][\uDC00-\uDFFF])
        | (?<punctuation>[^\s])
        """,
        RegexOptions.IgnorePatternWhitespace);

    private static readonly HashSet<string> Keywords =
    [
        with(comparer: StringComparer.Ordinal),
        "abstract", "as", "auto", "break", "case", "catch", "class", "closed", "const", "constexpr",
        "continue", "default", "delegate", "do", "else", "enum", "event", "explicit", "extern", "false",
        "field", "final", "for", "foreach", "get", "if", "include", "init", "inline", "interface",
        "internal", "is", "namespace", "new", "noexcept", "null", "nullptr", "operator", "out", "override",
        "params", "partial", "pragma", "private", "protected", "public", "readonly", "record", "ref",
        "required", "return", "sealed", "set", "sizeof", "static", "struct", "switch", "template",
        "this", "throw", "true", "try", "typedef", "typename", "union", "using", "var", "virtual",
        "void", "while", "with"
    ];

    private static readonly HashSet<string> Types =
    [
        with(comparer: StringComparer.Ordinal),
        "bool", "byte", "char", "decimal", "double", "float", "int", "long", "object", "short", "string",
        "uint", "ulong", "unsigned", "ushort", "int64_t", "size_t", "shared_ptr", "optional", "vector",
        "string_view"
    ];

    internal static SourceLine[] Highlight(string text, string language)
    {
        string source = text.Replace("\r\n", "\n").Replace('\r', '\n');
        var tokens = language switch
        {
            "html" => TokenizeHtml(source),
            "css" => Tokenize(source, CssTokens),
            _ => Tokenize(source, HostTokens)
        };

        List<SourceLine> lines = [];
        List<SourceToken> line = [];
        foreach (var token in tokens)
        {
            int start = 0;
            int newline;
            while ((newline = token.Text.IndexOf('\n', start)) >= 0)
            {
                if (newline > start)
                {
                    line.Add(new SourceToken(token.Kind, token.Text[start..newline]));
                }

                lines.Add(new SourceLine(lines.Count + 1, line.ToArray()));
                line.Clear();
                start = newline + 1;
            }

            if (start < token.Text.Length)
            {
                line.Add(start == 0 ? token : new SourceToken(token.Kind, token.Text[start..]));
            }
        }

        lines.Add(new SourceLine(lines.Count + 1, line.ToArray()));
        return lines.ToArray();
    }

    private static IEnumerable<SourceToken> TokenizeHtml(string source)
    {
        int position = 0;
        foreach (Match tag in HtmlTags.Matches(source))
        {
            if (tag.Index > position)
            {
                yield return new SourceToken("plain", source[position..tag.Index]);
            }

            if (tag.Value.StartsWith("<!--", StringComparison.Ordinal))
            {
                yield return new SourceToken("comment", tag.Value);
            }
            else
            {
                foreach (var token in Tokenize(tag.Value, TagTokens))
                {
                    yield return token;
                }
            }

            position = tag.Index + tag.Length;
        }

        if (position < source.Length)
        {
            yield return new SourceToken("plain", source[position..]);
        }
    }

    private static IEnumerable<SourceToken> Tokenize(string source, Regex pattern)
    {
        int position = 0;
        int cssDepth = 0;
        bool firstTagWord = true;

        foreach (Match match in pattern.Matches(source))
        {
            if (match.Index > position)
            {
                yield return new SourceToken("plain", source[position..match.Index]);
            }

            string kind = GroupName(match);
            if (kind == "word")
            {
                if (pattern == TagTokens)
                {
                    kind = firstTagWord ? "tag" : "attribute";
                    firstTagWord = false;
                }
                else if (pattern == CssTokens)
                {
                    kind = cssDepth == 0 ? "tag" : "plain";
                }
                else
                {
                    kind = ClassifyIdentifier(match.Value);
                }
            }
            else if (pattern == CssTokens && kind == "punctuation")
            {
                cssDepth += match.Value switch { "{" => 1, "}" => -1, _ => 0 };
            }

            yield return new SourceToken(kind, match.Value);
            position = match.Index + match.Length;
        }

        if (position < source.Length)
        {
            yield return new SourceToken("plain", source[position..]);
        }
    }

    private static string GroupName(Match match)
    {
        for (int i = 1; i < match.Groups.Count; i++)
        {
            var group = match.Groups[i];
            if (group.Success)
            {
                return group.Name;
            }
        }

        throw new InvalidOperationException("A syntax token must match a named group.");
    }

    private static string ClassifyIdentifier(string word)
    {
        if (Keywords.Contains(word))
        {
            return "keyword";
        }

        return Types.Contains(word) || char.IsUpper(word[0]) ? "type" : "plain";
    }
}