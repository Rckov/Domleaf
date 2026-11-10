using System.Globalization;

namespace Lavret.Binding.Expressions;

/// <summary>
/// Parses binding paths, literals, logical and equality operators, conditionals, and command calls with at most one argument.
/// </summary>
internal sealed class ExpressionReader
{
    private readonly string _text;
    private int _pos;

    /// <summary>
    /// Creates a reader positioned at the start of <paramref name="text"/>.
    /// </summary>
    public ExpressionReader(string text)
    {
        _text = text;
    }

    /// <summary>
    /// Why the last parse failed, empty before a failure.
    /// </summary>
    public string Error { get; private set; } = string.Empty;

    /// <summary>
    /// Parses the whole text as one expression. Returns null and sets <see cref="Error"/> when it is not valid or has trailing characters.
    /// </summary>
    public Expression? ParseTop()
    {
        Expression? expression = ParseConditional();
        SkipSpace();
        if (expression is not null && _pos < _text.Length)
        {
            Error = $"unexpected '{_text[_pos]}'";
            return null;
        }

        return expression;
    }

    private Expression? ParseConditional()
    {
        Expression? condition = ParseOr();
        if (condition is null)
        {
            return null;
        }

        SkipSpace();
        if (!Match("?"))
        {
            return condition;
        }

        Expression? whenTrue = ParseConditional();
        SkipSpace();
        if (whenTrue is null || !Match(":"))
        {
            Error = "expected ':' in conditional";
            return null;
        }

        Expression? whenFalse = ParseConditional();
        return whenFalse is null ? null : new ConditionalExpression(condition, whenTrue, whenFalse);
    }

    private Expression? ParseOr()
    {
        Expression? left = ParseAnd();
        while (left is not null)
        {
            SkipSpace();
            if (!Match("||"))
            {
                break;
            }

            Expression? right = ParseAnd();
            left = right is null ? null : new BinaryExpression(BinaryOperator.Or, left, right);
        }

        return left;
    }

    private Expression? ParseAnd()
    {
        Expression? left = ParseEquality();
        while (left is not null)
        {
            SkipSpace();
            if (!Match("&&"))
            {
                break;
            }

            Expression? right = ParseEquality();
            left = right is null ? null : new BinaryExpression(BinaryOperator.And, left, right);
        }

        return left;
    }

    private Expression? ParseEquality()
    {
        Expression? left = ParseUnary();
        if (left is null)
        {
            return null;
        }

        SkipSpace();
        BinaryOperator op;
        if (Match("=="))
        {
            op = BinaryOperator.Equal;
        }
        else if (Match("!="))
        {
            op = BinaryOperator.NotEqual;
        }
        else
        {
            return left;
        }

        Expression? right = ParseUnary();
        return right is null ? null : new BinaryExpression(op, left, right);
    }

    private Expression? ParseUnary()
    {
        SkipSpace();
        if (_pos < _text.Length && _text[_pos] == '!' && !(_pos + 1 < _text.Length && _text[_pos + 1] == '='))
        {
            _pos++;
            Expression? operand = ParseUnary();
            return operand is null ? null : new NotExpression(operand);
        }

        return ParsePrimary();
    }

    private Expression? ParsePrimary()
    {
        SkipSpace();
        if (_pos >= _text.Length)
        {
            Error = "expression is empty";
            return null;
        }

        char c = _text[_pos];
        if (c == '(')
        {
            _pos++;
            Expression? inner = ParseConditional();
            SkipSpace();
            if (inner is null || !Match(")"))
            {
                Error = "missing ')'";
                return null;
            }

            return inner;
        }

        if (c is '\'' or '"')
        {
            return ParseString();
        }

        if (char.IsDigit(c) || (c == '-' && _pos + 1 < _text.Length && char.IsDigit(_text[_pos + 1])))
        {
            return ParseNumber();
        }

        if (char.IsLetter(c) || c == '_')
        {
            return ParsePathOrKeyword();
        }

        Error = $"unexpected '{c}'";
        return null;
    }

    private LiteralExpression? ParseString()
    {
        char quote = _text[_pos++];
        int start = _pos;
        while (_pos < _text.Length && _text[_pos] != quote)
        {
            _pos++;
        }

        if (_pos >= _text.Length)
        {
            Error = "string is not closed";
            return null;
        }

        string value = _text[start.._pos];
        _pos++;
        return new LiteralExpression(value);
    }

    private LiteralExpression? ParseNumber()
    {
        int start = _pos++;
        while (_pos < _text.Length && (char.IsDigit(_text[_pos]) || _text[_pos] == '.'))
        {
            _pos++;
        }

        string number = _text[start.._pos];
        if (int.TryParse(number, NumberStyles.Integer, CultureInfo.InvariantCulture, out int integer))
        {
            return new LiteralExpression(integer);
        }

        if (double.TryParse(number, NumberStyles.Float, CultureInfo.InvariantCulture, out double real))
        {
            return new LiteralExpression(real);
        }

        Error = $"'{number}' is not a number";
        return null;
    }

    private Expression? ParsePathOrKeyword()
    {
        var segments = new List<string>();
        while (true)
        {
            int start = _pos;
            while (_pos < _text.Length && (char.IsLetterOrDigit(_text[_pos]) || _text[_pos] == '_'))
            {
                _pos++;
            }

            segments.Add(_text[start.._pos]);
            if (_pos < _text.Length && _text[_pos] == '.' && _pos + 1 < _text.Length && (char.IsLetter(_text[_pos + 1]) || _text[_pos + 1] == '_'))
            {
                _pos++;
                continue;
            }

            break;
        }

        if (segments.Count == 1)
        {
            switch (segments[0])
            {
                case "true":
                    return new LiteralExpression(true);
                case "false":
                    return new LiteralExpression(false);
                case "null":
                    return new LiteralExpression(null);
            }
        }

        var path = new PathExpression(segments.ToArray());
        SkipSpace();
        if (_pos < _text.Length && _text[_pos] == '(')
        {
            _pos++;
            SkipSpace();
            Expression? argument = null;
            if (_pos < _text.Length && _text[_pos] != ')')
            {
                argument = ParseConditional();
                if (argument is null)
                {
                    return null;
                }
            }

            SkipSpace();
            if (!Match(")"))
            {
                Error = "missing ')' after the command argument";
                return null;
            }

            return new CallExpression(path, argument);
        }

        return path;
    }

    private bool Match(string token)
    {
        if (string.CompareOrdinal(_text, _pos, token, 0, token.Length) == 0)
        {
            _pos += token.Length;
            return true;
        }

        return false;
    }

    private void SkipSpace()
    {
        while (_pos < _text.Length && char.IsWhiteSpace(_text[_pos]))
        {
            _pos++;
        }
    }
}