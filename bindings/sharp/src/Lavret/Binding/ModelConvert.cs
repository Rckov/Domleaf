using System.Globalization;

namespace Lavret.Binding;

/// <summary>
/// Converts values a page writes to the type of a model property; generated code calls it.
/// </summary>
public static class ModelConvert
{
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

        if (typeof(T) == typeof(string))
        {
            result = (T)(object)text;
            return true;
        }

        Type target = Nullable.GetUnderlyingType(typeof(T)) ?? typeof(T);
        if (target == typeof(int)) return int.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out int parsed) && Store(parsed, out result);
        if (target == typeof(long)) return long.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out long parsed) && Store(parsed, out result);
        if (target == typeof(double)) return double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out double parsed) && Store(parsed, out result);
        if (target == typeof(float)) return float.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out float parsed) && Store(parsed, out result);
        if (target == typeof(decimal)) return decimal.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out decimal parsed) && Store(parsed, out result);
        if (target == typeof(bool)) return bool.TryParse(text, out bool parsed) && Store(parsed, out result);
        if (target == typeof(DateTime)) return DateTime.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out DateTime parsed) && Store(parsed, out result);
        if (target == typeof(DateTimeOffset)) return TryParse<DateTimeOffset, T>(text, out result);
        if (target == typeof(DateOnly)) return TryParse<DateOnly, T>(text, out result);
        if (target == typeof(TimeOnly)) return TryParse<TimeOnly, T>(text, out result);
        if (target == typeof(TimeSpan)) return TryParse<TimeSpan, T>(text, out result);
        if (target == typeof(Guid)) return TryParse<Guid, T>(text, out result);

        if (target.IsEnum && Enum.TryParse(target, text, true, out object? enumeration))
        {
            result = (T)enumeration;
            return true;
        }

        return false;
    }

    private static bool TryParse<TParsed, T>(string text, out T result) where TParsed : IParsable<TParsed>
    {
        result = default!;
        return TParsed.TryParse(text, CultureInfo.InvariantCulture, out TParsed? parsed) && Store(parsed, out result);
    }

    private static bool Store<TParsed, T>(TParsed parsed, out T result)
    {
        result = (T)(object)parsed!;
        return true;
    }
}