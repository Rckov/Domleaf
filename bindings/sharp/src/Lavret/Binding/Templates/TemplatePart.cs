namespace Lavret.Binding.Templates;

/// <summary>
/// One piece of a <see cref="Template"/>: either literal text or a placeholder.
/// </summary>
internal readonly struct TemplatePart
{
    /// <summary>
    /// Creates a literal part.
    /// </summary>
    public TemplatePart(string literal)
    {
        Literal = literal;
        Placeholder = null;
    }

    /// <summary>
    /// Creates a placeholder part.
    /// </summary>
    public TemplatePart(Placeholder placeholder)
    {
        Literal = null;
        Placeholder = placeholder;
    }

    /// <summary>
    /// The text, or null when the part is a placeholder.
    /// </summary>
    public string? Literal { get; }

    /// <summary>
    /// The placeholder, or null when the part is text.
    /// </summary>
    public Placeholder? Placeholder { get; }
}