namespace Lavret.Binding;

public sealed class ValueConverters
{
    private readonly Dictionary<string, Func<object?, object?>> _converters =
        new(StringComparer.Ordinal);

    public ValueConverters Add(string name, Func<object?, object?> converter)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentNullException.ThrowIfNull(converter);
        _converters[name] = converter;
        return this;
    }

    internal object? Convert(string name, object? value)
    {
        if (!_converters.TryGetValue(name, out Func<object?, object?>? converter))
        {
            throw new InvalidOperationException($"Value converter '{name}' is not registered.");
        }

        return converter(value);
    }
}