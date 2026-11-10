namespace Lavret.Binding.Expressions;

/// <summary>
/// A constant: text, number, boolean or null. The value is boxed once when the expression is parsed.
/// </summary>
internal sealed class LiteralExpression : Expression
{
    private readonly object? _value;
    private readonly bool _truth;

    /// <summary>
    /// Creates a constant expression.
    /// </summary>
    public LiteralExpression(object? value)
    {
        _value = value;
        _truth = IsTrue(value);
    }

    /// <inheritdoc/>
    public override object? Evaluate(in EvaluationContext context) => _value;

    /// <inheritdoc/>
    public override bool EvaluateBool(in EvaluationContext context) => _truth;
}