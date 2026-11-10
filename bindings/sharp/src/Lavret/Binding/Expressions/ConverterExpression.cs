namespace Lavret.Binding.Expressions;

internal sealed class ConverterExpression(Expression value, string converter) : Expression
{
    public override object? Evaluate(in EvaluationContext context) =>
        context.Converters.Convert(converter, value.Evaluate(context));
}