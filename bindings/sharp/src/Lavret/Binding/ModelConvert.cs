using System.Globalization;
using System.Numerics;

namespace Lavret.Binding;

/// <summary>
/// Converts values a page writes to the type of a model property; generated code calls it.
/// </summary>
public static class ModelConvert
{
    private static readonly Dictionary<Type, Func<string, object?>> s_parsers = new()
    {
        [typeof(string)] = text => text,
        [typeof(int)] = text => Number<int>(text, NumberStyles.Integer),
        [typeof(long)] = text => Number<long>(text, NumberStyles.Integer),
        [typeof(double)] = text => Number<double>(text, NumberStyles.Float),
        [typeof(float)] = text => Number<float>(text, NumberStyles.Float),
        [typeof(decimal)] = text => Number<decimal>(text, NumberStyles.Float),
        [typeof(bool)] = text => bool.TryParse(text, out bool parsed) ? parsed : null,
        [typeof(DateTime)] = text => DateTime.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out DateTime parsed) ? parsed : null,
        [typeof(DateTimeOffset)] = Parsable<DateTimeOffset>,
        [typeof(DateOnly)] = Parsable<DateOnly>,
        [typeof(TimeOnly)] = Parsable<TimeOnly>,
        [typeof(TimeSpan)] = Parsable<TimeSpan>,
        [typeof(Guid)] = Parsable<Guid>,
    };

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

        string? text = value as string ?? Convert.ToString(value, CultureInfo.InvariantCulture);
        if (text is null)
        {
            return false;
        }

        Type target = Nullable.GetUnderlyingType(typeof(T)) ?? typeof(T);
        object? parsed = s_parsers.TryGetValue(target, out Func<string, object?>? parse)
            ? parse(text)
            : target.IsEnum && Enum.TryParse(target, text, true, out object? member) ? member : null;
        if (parsed is null)
        {
            return false;
        }

        result = (T)parsed;
        return true;
    }

    private static object? Number<TNumber>(string text, NumberStyles styles)
        where TNumber : INumberBase<TNumber> =>
        TNumber.TryParse(text, styles, CultureInfo.InvariantCulture, out TNumber? parsed) ? parsed : null;

    private static object? Parsable<TParsed>(string text)
        where TParsed : IParsable<TParsed> =>
        TParsed.TryParse(text, CultureInfo.InvariantCulture, out TParsed? parsed) ? parsed : null;
}