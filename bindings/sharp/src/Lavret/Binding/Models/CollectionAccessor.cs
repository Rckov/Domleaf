using System.Collections;

namespace Lavret.Binding.Models;

internal sealed class CollectionAccessor(ICollection collection) : IModelAccessor
{
    public bool TryGet(string name, out object? value)
    {
        if (name == "Count")
        {
            value = collection.Count;
            return true;
        }

        value = null;
        return false;
    }

    public bool TrySet(string name, object? value) => false;
}