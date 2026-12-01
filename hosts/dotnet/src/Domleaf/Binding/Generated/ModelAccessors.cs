using System.Collections;
using System.Collections.Concurrent;
using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace Domleaf.Binding.Generated;

/// <summary>
/// Registers model accessors supplied by generated code.
/// </summary>
[EditorBrowsable(EditorBrowsableState.Never)]
public static class ModelAccessors
{
    private static readonly ConcurrentDictionary<Type, Func<object, IModelAccessor>> s_factories = new();
    private static readonly ConditionalWeakTable<object, IModelAccessor> s_cache = [];

    /// <summary>
    /// Registers the accessor factory for a model type.
    /// </summary>
    /// <typeparam name="TModel">Model type served by the accessor factory.</typeparam>
    /// <param name="factory">Creates an accessor for the supplied model.</param>
    /// <exception cref="ArgumentNullException"><paramref name="factory"/> is null.</exception>
    /// <exception cref="InvalidOperationException">The type already has an accessor.</exception>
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
        return model as IModelAccessor ?? s_cache.GetValue(model, Create);
    }

    private static IModelAccessor Create(object model)
    {
        IModelAccessor? accessor = null;
        for (Type? type = model.GetType(); type is not null; type = type.BaseType)
        {
            if (s_factories.TryGetValue(type, out Func<object, IModelAccessor>? factory))
            {
                accessor = factory(model);
                break;
            }
        }

        return model is ICollection collection
            ? new CollectionAccessor(collection, accessor)
            : accessor ?? throw new InvalidOperationException(
                $"Type '{model.GetType()}' has no generated model accessor. Add [BindableModel].");
    }
}