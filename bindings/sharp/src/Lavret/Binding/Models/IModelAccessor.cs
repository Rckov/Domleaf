namespace Lavret.Binding.Models;

public interface IModelAccessor
{
    bool TryGet(string name, out object? value);

    bool TrySet(string name, object? value);
}