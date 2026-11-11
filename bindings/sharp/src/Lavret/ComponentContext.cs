namespace Lavret;

/// <summary>
/// The element a component model is created for.
/// </summary>
public sealed class ComponentContext(IReadOnlyDictionary<string, string> attributes)
{
    /// <summary>
    /// Returns the value of an attribute, or null when the element has none.
    /// </summary>
    public string? GetAttribute(string name) =>
        attributes.TryGetValue(name, out string? value) ? value : null;
}