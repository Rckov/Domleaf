using System.ComponentModel;

namespace Domleaf.Binding;

/// <summary>
/// Reads and writes the properties of a model by name for generated code.
/// </summary>
[EditorBrowsable(EditorBrowsableState.Never)]
public interface IModelAccessor
{
    /// <summary>
    /// Reads a model property by its binding name.
    /// </summary>
    /// <param name="name">Readable model property name.</param>
    /// <param name="value">Receives the property value on success.</param>
    /// <returns>True if the accessor recognizes the property and reads it.</returns>
    bool TryGet(string name, out object? value);

    /// <summary>
    /// Assigns a value through a writable model property.
    /// </summary>
    /// <param name="name">Writable model property name.</param>
    /// <param name="value">Value to assign.</param>
    /// <returns>False if the property is missing or read-only, or the value cannot be converted. Otherwise, true.</returns>
    bool TrySet(string name, object? value);
}
