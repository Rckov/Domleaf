using System.Globalization;

namespace Lavret.Binding.Expressions;

/// <summary>
/// A logical or comparison operator with two operands. The result is always a boolean.
/// </summary>
internal sealed class BinaryExpression : Expression
{
    private readonly BinaryOperator _operator;
    private readonly Expression _left;
    private readonly Expression _right;

    /// <summary>
    /// Creates an expression that applies <paramref name="op"/> to its operands.
    /// </summary>
    public BinaryExpression(BinaryOperator op, Expression left, Expression right)
    {
        _operator = op;
        _left = left;
        _right = right;
    }

    /// <inheritdoc/>
    public override object? Evaluate(in EvaluationContext context) => Box(EvaluateBool(context));

    /// <inheritdoc/>
    public override bool EvaluateBool(in EvaluationContext context)
    {
        switch (_operator)
        {
            case BinaryOperator.And:
                return _left.EvaluateBool(context) && _right.EvaluateBool(context);
            case BinaryOperator.Or:
                return _left.EvaluateBool(context) || _right.EvaluateBool(context);
        }

        object? left = _left.Evaluate(context);
        object? right = _right.Evaluate(context);
        bool equal = AreEqual(left, right);
        return _operator == BinaryOperator.Equal ? equal : !equal;
    }

    private bool AreEqual(object? left, object? right)
    {
        if (left is null || right is null)
        {
            return left is null && right is null;
        }

        if (left.GetType() != right.GetType()
            && left is byte or sbyte or short or ushort or int or uint or long or ulong or float or double or decimal
            && right is byte or sbyte or short or ushort or int or uint or long or ulong or float or double or decimal)
        {
            return Convert.ToDouble(left, CultureInfo.InvariantCulture) == Convert.ToDouble(right, CultureInfo.InvariantCulture);
        }

        return left.Equals(right);
    }
}