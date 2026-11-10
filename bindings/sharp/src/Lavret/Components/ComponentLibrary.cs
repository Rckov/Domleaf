namespace Lavret.Components;

public sealed class ComponentLibrary
{
    private readonly Dictionary<string, Func<ComponentContext, object>> _factories =
        new(StringComparer.OrdinalIgnoreCase);

    public ComponentLibrary SetModel(string tag, Func<ComponentContext, object> factory)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(tag);
        ArgumentNullException.ThrowIfNull(factory);
        _factories[tag] = factory;
        return this;
    }

    internal bool TryCreate(
        string tag,
        IReadOnlyDictionary<string, string> attributes,
        out object? model)
    {
        if (_factories.TryGetValue(tag, out Func<ComponentContext, object>? factory))
        {
            model = factory(new ComponentContext(attributes));
            return true;
        }

        model = null;
        return false;
    }
}