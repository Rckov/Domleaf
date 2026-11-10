namespace Lavret.Binding.Expressions;

/// <summary>
/// The negation <c>!operand</c>.
/// </summary>
internal sealed class NotExpression : Expression
{
    private readonly Expression _operand;

    /// <summary>
    /// Creates the negation of an expression.
    /// </summary>
    public NotExpression(Expression operand)
    {
        _operand = operand;
    }

    /// <inheritdoc/>
    public override object? Evaluate(in EvaluationContext context) => Box(EvaluateBool(context));

    /// <inheritdoc/>
    public override bool EvaluateBool(in EvaluationContext context) => !_operand.EvaluateBool(context);
}