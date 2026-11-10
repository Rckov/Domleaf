namespace Lavret.Binding.Expressions;

internal readonly struct EvaluationContext(
    object? root,
    Scope? scope,
    ValueConverters converters)
{
    public object? Root { get; } = root;

    public Scope? Scope { get; } = scope;

    public ValueConverters Converters { get; } = converters;
}