using System.Collections.Concurrent;

namespace Lavret.Binding;

/// <summary>
/// The accessors of the model types; generated code registers them.
/// </summary>
public static class ModelAccessors
{
    private static readonly ConcurrentDictionary<Type, Func<object, IModelAccessor>> s_factories = new();
    private static readonly System.Runtime.CompilerServices.ConditionalWeakTable<object, IModelAccessor> s_cache = new();

    public static void Register<TModel>(Func<TModel, IModelAccessor> factory) where TModel : class
    {
        ArgumentNullException.ThrowIfNull(factory);
        if (!s_factories.TryAdd(typeof(TModel), model => factory((TModel)model)))
        {
            throw new InvalidOperationException($"An accessor for '{typeof(TModel)}' is already registered.");
        }
    }

    internal static IModelAccessor For(object model)
    {
        if (model is IModelAccessor self)
        {
            return self;
        }

        return s_cache.GetValue(model, Create);
    }

    private static IModelAccessor Create(object model)
    {
        if (model is System.Collections.ICollection collection)
        {
            return new CollectionAccessor(collection);
        }

        for (Type? type = model.GetType(); type is not null; type = type.BaseType)
        {
            if (s_factories.TryGetValue(type, out Func<object, IModelAccessor>? factory))
            {
                return factory(model);
            }
        }

        throw new InvalidOperationException(
            $"Type '{model.GetType()}' has no generated model accessor. Add [GenerateAccessor].");
    }
}