using Lavret.Binding.Templates;
namespace Lavret.Binding.Expressions;

/// <summary>
/// Parses mixed literal text and binding placeholders, including their options, when the page is scanned rather than on each update.
/// </summary>
internal sealed class ExpressionParser
{
    private const string TwoWayOption = "mode=twoway";

    /// <summary>
    /// Parses template text, preserving invalid placeholders as literals; returns null when no valid placeholder is found.
    /// </summary>
    public Template? ParseTemplate(string text, string source)
    {
        if (!text.Contains('{'))
        {
            return null;
        }

        var parts = new List<TemplatePart>();
        var literal = new System.Text.StringBuilder();
        bool any = false;
        int i = 0;
        while (i < text.Length)
        {
            if (text[i] != '{')
            {
                literal.Append(text[i++]);
                continue;
            }

            int end = FindClosingBrace(text, i);
            if (end < 0)
            {
                literal.Append(text[i++]);
                continue;
            }

            string body = text.Substring(i + 1, end - i - 1);
            Placeholder? placeholder = ParsePlaceholder(body, source);
            if (placeholder is null)
            {
                literal.Append(text, i, end - i + 1);
            }
            else
            {
                if (literal.Length > 0)
                {
                    parts.Add(new TemplatePart(literal.ToString()));
                    literal.Clear();
                }

                parts.Add(new TemplatePart(placeholder));
                any = true;
            }

            i = end + 1;
        }

        if (!any)
        {
            return null;
        }

        if (literal.Length > 0)
        {
            parts.Add(new TemplatePart(literal.ToString()));
        }

        return new Template(parts.ToArray());
    }

    /// <summary>
    /// Parses the text between the braces of a placeholder, or returns null after reporting why it is not valid.
    /// </summary>
    public Placeholder? ParsePlaceholder(string body, string source)
    {
        List<string> pieces = SplitOptions(body);
        bool twoWay = false;
        for (int i = 1; i < pieces.Count; i++)
        {
            string option = pieces[i].Trim();
            if (option.Equals(TwoWayOption, StringComparison.OrdinalIgnoreCase))
            {
                twoWay = true;
            }
            else if (option.Length > 0)
            {
                return null;
            }
        }

        string expressionText = pieces[0];
        int pipe = expressionText.LastIndexOf('|');
        string? converter = null;
        if (pipe >= 0 && (pipe == 0 || expressionText[pipe - 1] != '|'))
        {
            converter = expressionText[(pipe + 1)..].Trim();
            expressionText = expressionText[..pipe].TrimEnd();
            if (converter.Length == 0)
            {
                return null;
            }
        }

        var reader = new ExpressionReader(expressionText);
        Expression? expression = reader.ParseTop();
        if (expression is null)
        {
            return null;
        }

        return new Placeholder(
            converter is null ? expression : new ConverterExpression(expression, converter),
            twoWay);
    }

    // Quotes hide braces, so a string literal may contain a closing brace.
    private int FindClosingBrace(string text, int open)
    {
        char quote = '\0';
        for (int i = open + 1; i < text.Length; i++)
        {
            char c = text[i];
            if (quote != '\0')
            {
                if (c == quote)
                {
                    quote = '\0';
                }
            }
            else if (c is '\'' or '"')
            {
                quote = c;
            }
            else if (c == '}')
            {
                return i;
            }
        }

        return -1;
    }

    // Commas inside quotes or parentheses belong to the expression, the others start an option.
    private List<string> SplitOptions(string body)
    {
        var parts = new List<string>();
        char quote = '\0';
        int depth = 0;
        int start = 0;
        for (int i = 0; i < body.Length; i++)
        {
            char c = body[i];
            if (quote != '\0')
            {
                if (c == quote)
                {
                    quote = '\0';
                }
            }
            else if (c is '\'' or '"')
            {
                quote = c;
            }
            else if (c == '(')
            {
                depth++;
            }
            else if (c == ')')
            {
                depth--;
            }
            else if (c == ',' && depth == 0)
            {
                parts.Add(body[start..i]);
                start = i + 1;
            }
        }

        parts.Add(body[start..]);
        return parts;
    }
}