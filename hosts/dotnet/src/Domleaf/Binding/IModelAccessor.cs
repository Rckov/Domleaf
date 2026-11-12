using System.ComponentModel;

namespace Domleaf.Binding;

/// <summary>
/// Reads and writes the properties of a model by name for generated code.
/// </summary>
[EditorBrowsable(EditorBrowsableState.Never)]
public interface IModelAccessor
{
    /// <summary>
    /// Reads a property; returns false when the model has no readable property with the name.
    /// </summary>
    bool TryGet(string name, out object? value);

    /// <summary>
    /// Writes a property; returns false when the model has no writable property with the name or the value does not convert to its type.
    /// </summary>
    bool TrySet(string name, object? value);
}