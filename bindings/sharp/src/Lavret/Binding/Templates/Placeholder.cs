using Lavret.Binding.Expressions;

namespace Lavret.Binding.Templates;

/// <summary>
/// One <c>{...}</c> placeholder: the expression and its options such as <c>mode=twoway</c>.
/// </summary>
internal sealed class Placeholder
{
    /// <summary>
    /// Creates a placeholder.
    /// </summary>
    public Placeholder(Expression expression, bool twoWay)
    {
        Expression = expression;
        TwoWay = twoWay;
    }

    /// <summary>
    /// What the placeholder evaluates.
    /// </summary>
    public Expression Expression { get; }

    /// <summary>
    /// True when the user may change the bound value in the page and the change goes back to the model.
    /// </summary>
    public bool TwoWay { get; }
}