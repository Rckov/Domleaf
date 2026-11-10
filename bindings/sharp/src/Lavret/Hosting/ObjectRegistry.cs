using System.Collections.Specialized;
using System.ComponentModel;

namespace Lavret.Hosting;

/// <summary>
/// Gives model objects the ids the engine refers to them by and counts the engine references.
/// </summary>
/// <remarks>
/// An object keeps one id while the engine holds it, so change notifications reach every binding
/// that read it. Notifications may come from any thread.
/// </remarks>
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
        _propertyChanged = OnPropertyChanged;
        _collectionChanged = OnCollectionChanged;
    }

    /// <summary>
    /// Returns the id of an object and counts one engine reference to it.
    /// </summary>
    public ulong Add(object target)
    {
        ulong id;
        lock (_gate)
        {
            if (_ids.TryGetValue(target, out id))
            {
                _entries[id].References++;
                return id;
            }

            id = ++_lastId;
            _ids.Add(target, id);
            _entries.Add(id, new Entry(target));
        }

        if (target is INotifyPropertyChanged properties)
        {
            properties.PropertyChanged += _propertyChanged;
        }

        if (target is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged += _collectionChanged;
        }

        return id;
    }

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
        object target;
        lock (_gate)
        {
            Entry entry = Find(id);
            if (--entry.References > 0)
            {
                return;
            }

            target = entry.Target;
            _entries.Remove(id);
            _ids.Remove(target);
        }

        if (target is INotifyPropertyChanged properties)
        {
            properties.PropertyChanged -= _propertyChanged;
        }

        if (target is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged -= _collectionChanged;
        }
    }

    private Entry Find(ulong id) => _entries.TryGetValue(id, out Entry? entry)
        ? entry
        : throw new InvalidOperationException($"Model object {id} is not registered.");

    private void OnPropertyChanged(object? sender, PropertyChangedEventArgs args) =>
        Notify(sender, args.PropertyName);

    private void OnCollectionChanged(object? sender, NotifyCollectionChangedEventArgs args) =>
        Notify(sender, null);

    private void Notify(object? sender, string? property)
    {
        ulong id;
        lock (_gate)
        {
            // An event raised on another thread may arrive after the engine released the object.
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
    }
}