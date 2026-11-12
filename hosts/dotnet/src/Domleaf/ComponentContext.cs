namespace Domleaf;

/// <summary>
/// The element a component model is created for.
/// </summary>
public sealed class ComponentContext
{
    private readonly IReadOnlyDictionary<string, string> _attributes;

    internal ComponentContext(IReadOnlyDictionary<string, string> attributes)
    {
        _attributes = attributes;
    }

    /// <summary>
    /// Returns the value of an attribute, or null when the element has none; names ignore case.
    /// </summary>
    public string? GetAttribute(string name) =>
        _attributes.TryGetValue(name, out string? value) ? value : null;
}