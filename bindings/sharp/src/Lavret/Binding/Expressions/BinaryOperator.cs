namespace Lavret.Binding.Expressions;

/// <summary>
/// The operators of <see cref="BinaryExpression"/>.
/// </summary>
internal enum BinaryOperator
{
    /// <summary>
    /// Both sides are true; the right side is not evaluated when the left one is false.
    /// </summary>
    And,

    /// <summary>
    /// One side is true; the right side is not evaluated when the left one is true.
    /// </summary>
    Or,

    /// <summary>
    /// The sides are equal, numbers of different types by their value.
    /// </summary>
    Equal,

    /// <summary>
    /// The sides are not equal.
    /// </summary>
    NotEqual,
}