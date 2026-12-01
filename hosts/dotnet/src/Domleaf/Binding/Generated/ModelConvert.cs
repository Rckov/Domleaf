using System.Buffers;
using System.ComponentModel;
using System.Globalization;
using System.Numerics;
using System.Text;

namespace Domleaf.Binding.Generated;

/// <summary>
/// Converts values a page writes to the type of a model property for generated code.
/// </summary>
[EditorBrowsable(EditorBrowsableState.Never)]
public static class ModelConvert
{
    private const string AsciiWhitespace = " \t\n\r\f\v";
    private static readonly SearchValues<char> s_integerChars = SearchValues.Create("0123456789+-");
    private static readonly SearchValues<char> s_realChars = SearchValues.Create("0123456789+-.eE");

    private static readonly Dictionary<Type, Func<object, object?>> s_wireConversions = new()
    {
        [typeof(bool)] = value => value is string text ? ParseBoolean(text.AsSpan().Trim(AsciiWhitespace)) : null,
        [typeof(string)] = FormatText,
        [typeof(sbyte)] = Integer<sbyte>,
        [typeof(byte)] = Integer<byte>,
        [typeof(short)] = Integer<short>,
        [typeof(ushort)] = Integer<ushort>,
        [typeof(int)] = Integer<int>,
        [typeof(uint)] = Integer<uint>,
        [typeof(long)] = Integer<long>,
        [typeof(ulong)] = Integer<ulong>,
        [typeof(float)] = Real<float>,
        [typeof(double)] = Real<double>,
    };

    private static readonly Dictionary<Type, Func<string, object?>> s_parsers = new()
    {
        [typeof(char)] = text => char.TryParse(text, out char parsed) ? parsed : null,
        [typeof(decimal)] = text => decimal.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out decimal parsed) ? parsed : null,
        [typeof(DateTime)] = text => DateTime.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out DateTime parsed) ? parsed : null,
        [typeof(DateTimeOffset)] = Parsable<DateTimeOffset>,
        [typeof(DateOnly)] = Parsable<DateOnly>,
        [typeof(TimeOnly)] = Parsable<TimeOnly>,
        [typeof(TimeSpan)] = Parsable<TimeSpan>,
        [typeof(Guid)] = Parsable<Guid>,
    };

    /// <summary>
    /// Converts a value to <typeparamref name="T"/>; null converts to reference and nullable types only.
    /// </summary>
    /// <typeparam name="T">Target type of the converted value.</typeparam>
    /// <param name="value">Value supplied by the binding.</param>
    /// <param name="result">Receives the converted value on success.</param>
    /// <returns>True if the value can be represented by the target type.</returns>
    public static bool TryConvert<T>(object? value, out T result)
    {
        if (value is T same)
        {
            result = same;
            return true;
        }

        result = default!;
        if (value is null)
        {
            return !typeof(T).IsValueType || Nullable.GetUnderlyingType(typeof(T)) is not null;
        }

        Type target = Nullable.GetUnderlyingType(typeof(T)) ?? typeof(T);
        object? parsed;
        if (s_wireConversions.TryGetValue(target, out Func<object, object?>? convert))
        {
            parsed = convert(value);
        }
        else
        {
            string? text = Convert.ToString(value, CultureInfo.InvariantCulture);
            if (text is null)
            {
                return false;
            }

            if (s_parsers.TryGetValue(target, out Func<string, object?>? parse))
            {
                parsed = parse(text);
            }
            else if (!target.IsEnum || !Enum.TryParse(target, text, true, out parsed))
            {
                return false;
            }
        }
        if (parsed is null)
        {
            return false;
        }

        result = (T)parsed;
        return true;
    }

    private static bool? ParseBoolean(ReadOnlySpan<char> text)
    {
        if (Ascii.EqualsIgnoreCase(text, "true"))
        {
            return true;
        }

        if (Ascii.EqualsIgnoreCase(text, "false"))
        {
            return false;
        }

        return null;
    }

    private static object? Integer<TNumber>(object value) where TNumber : struct, IBinaryInteger<TNumber>
    {
        long number;
        if (value is string text)
        {
            ReadOnlySpan<char> digits = text.AsSpan().Trim(AsciiWhitespace);
            if (digits.ContainsAnyExcept(s_integerChars) ||
                !long.TryParse(digits, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out number))
            {
                return null;
            }
        }
        else if (value is double real && real >= long.MinValue && real < -(double)long.MinValue && real == Math.Truncate(real))
        {
            number = (long)real;
        }
        else if (value is int or long)
        {
            number = Convert.ToInt64(value, CultureInfo.InvariantCulture);
        }
        else
        {
            return null;
        }

        TNumber result = TNumber.CreateSaturating(number);
        return long.CreateSaturating(result) == number ? result : null;
    }

    private static object? Real<TNumber>(object value) where TNumber : struct, IFloatingPointIeee754<TNumber>
    {
        if (value is int or long)
        {
            return TNumber.CreateChecked(Convert.ToInt64(value, CultureInfo.InvariantCulture));
        }

        if (value is double number)
        {
            TNumber converted = TNumber.CreateChecked(number);
            return double.IsFinite(number) && !TNumber.IsFinite(converted) ? null : converted;
        }

        if (value is not string text)
        {
            return null;
        }

        ReadOnlySpan<char> token = text.AsSpan().Trim(AsciiWhitespace);
        if (Ascii.EqualsIgnoreCase(token, "NaN"))
        {
            return TNumber.NaN;
        }

        if (Ascii.EqualsIgnoreCase(token, "Infinity") || Ascii.EqualsIgnoreCase(token, "+Infinity"))
        {
            return TNumber.PositiveInfinity;
        }

        if (Ascii.EqualsIgnoreCase(token, "-Infinity"))
        {
            return TNumber.NegativeInfinity;
        }

        return !token.ContainsAnyExcept(s_realChars) &&
            TNumber.TryParse(token, NumberStyles.Float, CultureInfo.InvariantCulture, out TNumber result) &&
            TNumber.IsFinite(result) ? result : null;
    }

    private static string? FormatText(object value)
    {
        if (value is bool flag)
        {
            return flag ? "true" : "false";
        }

        if (value is int or long)
        {
            return Convert.ToString(value, CultureInfo.InvariantCulture);
        }

        if (value is not double real)
        {
            return null;
        }

        string formatted = real.ToString("G17", CultureInfo.InvariantCulture);
        int exponent = formatted.IndexOf('E', StringComparison.Ordinal);
        if (exponent < 0)
        {
            return formatted;
        }

        int power = int.Parse(formatted.AsSpan(exponent + 1), CultureInfo.InvariantCulture);
        return string.Concat(formatted.AsSpan(0, exponent), "e", power.ToString(CultureInfo.InvariantCulture));
    }

    private static object? Parsable<TParsed>(string text)
        where TParsed : IParsable<TParsed>
    {
        return TParsed.TryParse(text, CultureInfo.InvariantCulture, out TParsed? parsed) ? parsed : null;
    }
}