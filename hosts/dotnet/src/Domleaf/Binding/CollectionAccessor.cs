using System.Collections;

namespace Domleaf.Binding;

internal sealed class CollectionAccessor(ICollection collection, IModelAccessor? model) : IModelAccessor
{
    public bool TryGet(string name, out object? value)
    {
        if (name == "Count")
        {
            value = collection.Count;
            return true;
        }

        if (model is not null)
        {
            return model.TryGet(name, out value);
        }

        value = null;
        return false;
    }

    public bool TrySet(string name, object? value)
    {
        return name != "Count" && model is not null && model.TrySet(name, value);
    }
}