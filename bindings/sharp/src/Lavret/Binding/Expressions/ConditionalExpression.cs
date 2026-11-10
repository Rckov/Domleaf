namespace Lavret.Binding.Expressions;

/// <summary>
/// The conditional <c>condition ? whenTrue : whenFalse</c>. Only the chosen branch is evaluated, so only its reads are tracked.
/// </summary>
internal sealed class ConditionalExpression : Expression
{
    private readonly Expression _condition;
    private readonly Expression _whenTrue;
    private readonly Expression _whenFalse;

    /// <summary>
    /// Creates a conditional expression.
    /// </summary>
    public ConditionalExpression(Expression condition, Expression whenTrue, Expression whenFalse)
    {
        _condition = condition;
        _whenTrue = whenTrue;
        _whenFalse = whenFalse;
    }

    /// <inheritdoc/>
    public override object? Evaluate(in EvaluationContext context)
    {
        return _condition.EvaluateBool(context) ? _whenTrue.Evaluate(context) : _whenFalse.Evaluate(context);
    }

    /// <inheritdoc/>
    public override bool EvaluateBool(in EvaluationContext context)
    {
        return _condition.EvaluateBool(context) ? _whenTrue.EvaluateBool(context) : _whenFalse.EvaluateBool(context);
    }
}