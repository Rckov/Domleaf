namespace Lavret.Binding.Expressions;

/// <summary>
/// A command path with an optional argument; evaluation returns the command, and the event binding evaluates the argument when executing it.
/// </summary>
internal sealed class CallExpression : Expression
{
    /// <summary>
    /// Creates a call of <paramref name="command"/> with an optional argument.
    /// </summary>
    public CallExpression(PathExpression command, Expression? argument)
    {
        Command = command;
        Argument = argument;
    }

    /// <summary>
    /// The path to the command object.
    /// </summary>
    public PathExpression Command { get; }

    /// <summary>
    /// The expression evaluated as the command parameter, or null.
    /// </summary>
    public Expression? Argument { get; }

    /// <inheritdoc/>
    public override object? Evaluate(in EvaluationContext context) => Command.Evaluate(context);
}