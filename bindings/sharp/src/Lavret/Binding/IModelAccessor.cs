namespace Lavret.Binding;

/// <summary>
/// Reads and writes the properties of a model by name; generated code implements it.
/// </summary>
public interface IModelAccessor
{
    bool TryGet(string name, out object? value);

    bool TrySet(string name, object? value);
}