namespace Lavret.Components;

public sealed class ComponentContext(IReadOnlyDictionary<string, string> attributes)
{
    public string? GetAttribute(string name) =>
        attributes.TryGetValue(name, out string? value) ? value : null;
}