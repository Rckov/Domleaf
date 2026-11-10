using Lavret.Binding.Expressions;

namespace Lavret.Binding.Templates;

/// <summary>
/// Text mixed with placeholders, for example <c>Hello {Name}!</c>. Immutable after parsing and evaluated into a shared character buffer.
/// </summary>
internal sealed class Template
{
    private readonly TemplatePart[] _parts;

    /// <summary>
    /// Creates a template from its parts, in order.
    /// </summary>
    public Template(TemplatePart[] parts)
    {
        _parts = parts;
    }

    /// <summary>
    /// Gets the expression when the template consists of a single placeholder; otherwise, null.
    /// </summary>
    public Placeholder? Single => _parts.Length == 1 ? _parts[0].Placeholder : null;

    /// <summary>
    /// Appends the text of the template to the buffer: literals as written and each placeholder in display form.
    /// </summary>
    public void AppendTo(in EvaluationContext context, CharBuffer buffer)
    {
        foreach (TemplatePart part in _parts)
        {
            if (part.Literal is { } literal)
            {
                buffer.Append(literal);
            }
            else
            {
                buffer.AppendDisplay(part.Placeholder!.Expression.Evaluate(context));
            }
        }
    }
}