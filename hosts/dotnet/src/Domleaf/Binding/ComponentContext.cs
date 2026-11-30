namespace Domleaf.Binding;

/// <summary>
/// Initial string attributes of the element a component model is created for.
/// Declared reactive parameters are assigned to the returned model after the factory runs.
/// </summary>
public sealed class ComponentContext
{
    private readonly IReadOnlyDictionary<string, string> _attributes;

    internal ComponentContext(IReadOnlyDictionary<string, string> attributes) => _attributes = attributes;

    /// <summary>
    /// Returns the value of an attribute, or null when the element has none; names ignore case.
    /// </summary>
    /// <param name="name">Attribute name.</param>
    /// <returns>The attribute text, or null if the attribute is absent.</returns>
    public string? GetAttribute(string name)
    {
        return _attributes.TryGetValue(name, out string? value) ? value : null;
    }
}
