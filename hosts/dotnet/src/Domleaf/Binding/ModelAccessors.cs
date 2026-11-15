using System.Collections;
using System.Collections.Concurrent;
using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace Domleaf.Binding;

/// <summary>
/// The accessors of the model types, registered by generated code.
/// </summary>
[EditorBrowsable(EditorBrowsableState.Never)]
public static class ModelAccessors
{
    private static readonly ConcurrentDictionary<Type, Func<object, IModelAccessor>> s_factories = new();
    private static readonly ConditionalWeakTable<object, IModelAccessor> s_cache = new();

    /// <summary>
    /// Registers the accessor factory of a model type; a type registers once.
    /// </summary>
    /// <exception cref="InvalidOperationException">The type already has an accessor.</exception>
    public static void Register<TModel>(Func<TModel, IModelAccessor> factory) where TModel : class
    {
        ArgumentNullException.ThrowIfNull(factory);
        if (!s_factories.TryAdd(typeof(TModel), model => factory((TModel)model)))
        {
            throw new InvalidOperationException($"An accessor for '{typeof(TModel)}' is already registered.");
        }
    }

    internal static IModelAccessor For(object model) =>
        model as IModelAccessor ?? s_cache.GetValue(model, Create);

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

        if (model is ICollection collection)
        {
            return new CollectionAccessor(collection, accessor);
        }

        return accessor ?? throw new InvalidOperationException(
            $"Type '{model.GetType()}' has no generated model accessor. Add [BindableModel].");
    }
}