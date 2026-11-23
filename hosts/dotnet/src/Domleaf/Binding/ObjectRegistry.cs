using System.Collections.Specialized;
using System.ComponentModel;
using System.Windows.Input;

namespace Domleaf.Binding;

/// <summary>
/// Gives model objects the ids the engine refers to them by, counts its references and reports their changes.
/// </summary>
internal sealed class ObjectRegistry
{
    private readonly Dispatcher _dispatcher;
    private readonly Lock _gate = new();
    private readonly Dictionary<ulong, Entry> _entries = [];
    private readonly Dictionary<object, ulong> _ids = new(ReferenceEqualityComparer.Instance);
    private readonly PropertyChangedEventHandler _propertyChanged;
    private readonly NotifyCollectionChangedEventHandler _collectionChanged;
    private ulong _lastId;

    public ObjectRegistry(Dispatcher dispatcher)
    {
        _dispatcher = dispatcher;
        _propertyChanged = (sender, args) => Notify(sender, args.PropertyName);
        _collectionChanged = (sender, _) => Notify(sender, null);
    }

    /// <summary>
    /// Returns the id of an object and counts one engine reference to it.
    /// </summary>
    public ulong Add(object target)
    {
        lock (_gate)
        {
            if (_ids.TryGetValue(target, out ulong id))
            {
                _entries[id].References++;
                return id;
            }

            id = ++_lastId;
            _ids.Add(target, id);
            Entry entry = new(target);
            _entries.Add(id, entry);
            Subscribe(target);
            if (target is ICommand command)
            {
                entry.CommandChanged = (_, _) => _dispatcher.NotifyChanged(id, null);
                command.CanExecuteChanged += entry.CommandChanged;
            }
            return id;
        }
    }

    /// <exception cref="InvalidOperationException">The id is not registered.</exception>
    public object Get(ulong id)
    {
        lock (_gate)
        {
            return Find(id).Target;
        }
    }

    public void Retain(ulong id)
    {
        lock (_gate)
        {
            Find(id).References++;
        }
    }

    public void Release(ulong id)
    {
        lock (_gate)
        {
            Entry entry = Find(id);
            if (--entry.References > 0)
            {
                return;
            }

            _entries.Remove(id);
            _ids.Remove(entry.Target);
            Unsubscribe(entry.Target);
            if (entry.Target is ICommand command)
            {
                command.CanExecuteChanged -= entry.CommandChanged;
            }
        }
    }

    private Entry Find(ulong id) => _entries.TryGetValue(id, out Entry? entry)
        ? entry
        : throw new InvalidOperationException($"Model object {id} is not registered.");

    private void Subscribe(object target)
    {
        if (target is INotifyPropertyChanged properties)
        {
            properties.PropertyChanged += _propertyChanged;
        }

        if (target is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged += _collectionChanged;
        }
    }

    private void Unsubscribe(object target)
    {
        if (target is INotifyPropertyChanged properties)
        {
            properties.PropertyChanged -= _propertyChanged;
        }

        if (target is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged -= _collectionChanged;
        }
    }

    private void Notify(object? sender, string? property)
    {
        ulong id;
        lock (_gate)
        {
            if (sender is null || !_ids.TryGetValue(sender, out id))
            {
                return;
            }
        }

        _dispatcher.NotifyChanged(id, property);
    }

    private sealed class Entry(object target)
    {
        public object Target { get; } = target;

        public int References { get; set; } = 1;

        public EventHandler? CommandChanged { get; set; }
    }
}