using Lavret.Binding.Models;

namespace Lavret.Binding.Expressions;

internal sealed class PathExpression(string[] segments) : Expression
{
    public string[] Segments { get; } = segments;

    public override object? Evaluate(in EvaluationContext context) => EvaluateSegments(context, Segments.Length);

    public bool TrySet(in EvaluationContext context, object? value)
    {
        object? owner = EvaluateOwner(context);
        return owner is not null && ModelAccessors.For(owner).TrySet(Segments[^1], value);
    }

    private object? EvaluateOwner(in EvaluationContext context)
    {
        if (Segments.Length == 1)
        {
            return FindScope(context) is null ? context.Root : null;
        }

        return EvaluateSegments(context, Segments.Length - 1);
    }

    private object? EvaluateSegments(in EvaluationContext context, int length)
    {
        Scope? scope = FindScope(context);
        object? current = scope is null ? context.Root : scope.Value;
        int index = scope is null ? 0 : 1;
        for (; index < length && current is not null; index++)
        {
            IModelAccessor accessor = ModelAccessors.For(current);
            current = accessor.TryGet(Segments[index], out object? value) ? value : null;
        }

        return current;
    }

    private Scope? FindScope(in EvaluationContext context)
    {
        Scope? scope = context.Scope;
        while (scope is not null && scope.Name != Segments[0])
        {
            scope = scope.Parent;
        }

        return scope;
    }
}