using System.Collections;
using System.Collections.Specialized;
using System.ComponentModel;
using System.Globalization;
using System.Windows.Input;
using Lavret.Binding.Expressions;
using Lavret.Binding.Templates;
using Lavret.Components;
using Lavret.Interop;
using Lavret.Resources;

namespace Lavret.Binding;

internal sealed class BindingSet : IDisposable
{
    private readonly NativeCore _core;
    private readonly ulong _document;
    private readonly object _model;
    private readonly IResourceProvider? _resources;
    private readonly ComponentLibrary? _components;
    private readonly ValueConverters _converters;
    private readonly string? _source;
    private readonly Action _invalidated;
    private readonly ExpressionParser _parser = new();
    private readonly CharBuffer _buffer = new();
    private readonly List<ValueBinding> _values = [];
    private readonly List<EachBinding> _collections = [];
    private readonly Dictionary<EventKey, EventBinding> _events = [];
    private readonly Dictionary<ulong, ulong> _parentByNode = [];
    private readonly Dictionary<ulong, Dictionary<string, string>> _deferredAttributes = [];
    private readonly Dictionary<object, int> _subscriptions = new(ReferenceEqualityComparer.Instance);
    private readonly Dictionary<string, NodeBlueprint[]> _componentViews =
        new(StringComparer.OrdinalIgnoreCase);
    private volatile bool _dirty = true;

    public BindingSet(
        NativeCore core,
        ulong document,
        object model,
        IResourceProvider? resources,
        ComponentLibrary? components,
        ValueConverters? converters,
        string? source,
        Action invalidated)
    {
        _core = core;
        _document = document;
        _model = model;
        _resources = resources;
        _components = components;
        _converters = converters ?? new ValueConverters();
        _source = source;
        _invalidated = invalidated;
        Subscribe(model);
        LoadComponentViews();
        ScanNode(core.Root(document), 0, model, null, null);
    }

    public bool Refresh()
    {
        if (!_dirty)
        {
            return false;
        }

        _dirty = false;
        bool changed = false;
        for (int index = 0; index < _collections.Count; index++)
        {
            changed |= _collections[index].Refresh();
        }

        for (int index = 0; index < _values.Count; index++)
        {
            changed |= _values[index].Refresh();
        }

        return changed;
    }

    public bool UpdateViewport()
    {
        for (int index = 0; index < _collections.Count; index++)
        {
            _collections[index].MeasureViewport();
        }

        bool changed = false;
        for (int index = 0; index < _collections.Count; index++)
        {
            changed |= _collections[index].ApplyViewport();
        }

        return changed;
    }

    public void Dispatch(UiEvent item)
    {
        ulong node = item.Target;
        while (node != 0)
        {
            if (_events.TryGetValue(new EventKey(node, item.Kind), out EventBinding? binding))
            {
                binding.Invoke(item.Text);
                return;
            }

            if (item.Kind != 0 || !_parentByNode.TryGetValue(node, out ulong parent))
            {
                return;
            }

            node = parent;
        }
    }

    public void Dispose()
    {
        foreach (object source in _subscriptions.Keys)
        {
            if (source is INotifyPropertyChanged notifier)
            {
                notifier.PropertyChanged -= ModelChanged;
            }

            if (source is INotifyCollectionChanged collection)
            {
                collection.CollectionChanged -= CollectionChanged;
            }
        }

    }

    private void ScanNode(
        ulong node,
        ulong parent,
        object root,
        Scope? scope,
        List<ValueBinding>? ownerBindings)
    {
        _parentByNode[node] = parent;
        NodeSnapshot snapshot = _core.Snapshot(_document, node);
        if (snapshot.Kind == 3)
        {
            Template? template = _parser.ParseTemplate(snapshot.Text, "text");
            if (template is not null)
            {
                AddValue(new ValueBinding(this, node, null, template, root, scope), ownerBindings);
            }

            return;
        }

        if (snapshot.Kind != 0 && snapshot.Kind != 1)
        {
            return;
        }

        Dictionary<string, string> attributes = Attributes(snapshot);
        if (_deferredAttributes.Remove(node, out Dictionary<string, string>? deferred))
        {
            foreach ((string name, string value) in deferred)
            {
                attributes[name] = value;
            }
        }

        if (snapshot.Name.Equals("template", StringComparison.OrdinalIgnoreCase)
            && attributes.TryGetValue("each", out string? each))
        {
            AddCollection(node, parent, each, attributes, snapshot.Children, root, scope);
            return;
        }

        ScanAttributes(node, attributes, root, scope, ownerBindings);

        if (_componentViews.TryGetValue(snapshot.Name, out NodeBlueprint[]? componentView)
            && _components?.TryCreate(snapshot.Name, attributes, out object? componentModel) == true
            && componentModel is not null)
        {
            Subscribe(componentModel);

            for (int index = 0; index < componentView.Length; index++)
            {
                ulong child = Clone(componentView[index]);
                _core.Append(_document, node, child);
                ScanNode(child, node, componentModel, null, ownerBindings);
            }

            return;
        }

        for (int index = 0; index < snapshot.Children.Count; index++)
        {
            ScanNode(snapshot.Children[index], node, root, scope, ownerBindings);
        }
    }

    private void ScanAttributes(
        ulong node,
        Dictionary<string, string> attributes,
        object root,
        Scope? scope,
        List<ValueBinding>? ownerBindings)
    {
        foreach ((string name, string value) in attributes)
        {
            Template? template = _parser.ParseTemplate(value, name);
            if (template is null)
            {
                continue;
            }

            uint? eventKind = name.ToLowerInvariant() switch
            {
                "onclick" => 0,
                "oninput" => 1,
                "onchange" => 2,
                "onsubmit" => 3,
                "onfocus" => 4,
                "onblur" => 5,
                _ => null,
            };
            if (eventKind is { } kind && template.Single is { } eventPlaceholder)
            {
                _events[new EventKey(node, kind)] =
                    new EventBinding(eventPlaceholder.Expression, root, scope, _converters);
                _core.RemoveAttribute(_document, node, name);
                continue;
            }

            var binding = new ValueBinding(this, node, name, template, root, scope);
            AddValue(binding, ownerBindings);
            if (template.Single is { TwoWay: true, Expression: PathExpression path })
            {
                _events[new EventKey(node, 1)] = new EventBinding(path, root, scope, _converters, write: true);
                _events[new EventKey(node, 2)] = new EventBinding(path, root, scope, _converters, write: true);
            }
        }
    }

    private void AddCollection(
        ulong templateNode,
        ulong parent,
        string declaration,
        Dictionary<string, string> attributes,
        IReadOnlyList<ulong> templateChildren,
        object root,
        Scope? scope)
    {
        int separator = declaration.IndexOf(" in ", StringComparison.Ordinal);
        if (separator <= 0)
        {
            throw new InvalidOperationException($"Invalid each expression '{declaration}'.");
        }

        string variable = declaration[..separator].Trim();
        string expressionText = declaration[(separator + 4)..].Trim();
        Placeholder expression = _parser.ParsePlaceholder(expressionText, "each")
            ?? throw new InvalidOperationException($"Invalid each expression '{declaration}'.");
        NodeSnapshot parentSnapshot = _core.Snapshot(_document, parent);
        int position = -1;
        for (int index = 0; index < parentSnapshot.Children.Count; index++)
        {
            if (parentSnapshot.Children[index] == templateNode)
            {
                position = index;
                break;
            }
        }

        ulong anchor = position >= 0 && position + 1 < parentSnapshot.Children.Count
            ? parentSnapshot.Children[position + 1]
            : 0;
        NodeBlueprint[] blueprints = new NodeBlueprint[templateChildren.Count];
        for (int index = 0; index < templateChildren.Count; index++)
        {
            blueprints[index] = Capture(templateChildren[index]);
        }

        double itemHeight = 0;
        if (attributes.ContainsKey("virtualize"))
        {
            bool parsed = attributes.TryGetValue("item-height", out string? value)
                && double.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out itemHeight);
            if (!parsed || !double.IsFinite(itemHeight) || itemHeight <= 0)
            {
                throw new InvalidOperationException("virtualize requires a positive item-height.");
            }
        }

        _core.Remove(_document, templateNode);
        _parentByNode.Remove(templateNode);
        _collections.Add(new EachBinding(
            this,
            parent,
            anchor,
            variable,
            expression.Expression,
            blueprints,
            itemHeight,
            root,
            scope));
    }

    private void AddValue(ValueBinding binding, List<ValueBinding>? ownerBindings)
    {
        _values.Add(binding);
        ownerBindings?.Add(binding);
    }

    private ulong Clone(NodeBlueprint blueprint)
    {
        ulong node = blueprint.Kind == 3
            ? _core.CreateText(_document, blueprint.Text)
            : _core.CreateElement(_document, blueprint.Name);
        if (blueprint.Kind != 3)
        {
            Dictionary<string, string>? deferred = null;
            foreach ((string name, string value) in blueprint.Attributes)
            {
                if (IsResourceAttribute(name) && value.Contains('{'))
                {
                    deferred ??= new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                    deferred[name] = value;
                }
                else
                {
                    _core.SetAttribute(_document, node, name, value);
                }
            }

            if (deferred is not null)
            {
                _deferredAttributes[node] = deferred;
            }

            for (int index = 0; index < blueprint.Children.Length; index++)
            {
                ulong child = Clone(blueprint.Children[index]);
                _core.Append(_document, node, child);
            }
        }

        return node;
    }

    private static bool IsResourceAttribute(string name) =>
        name.Equals("src", StringComparison.OrdinalIgnoreCase)
        || name.Equals("srcset", StringComparison.OrdinalIgnoreCase)
        || name.Equals("href", StringComparison.OrdinalIgnoreCase)
        || name.Equals("poster", StringComparison.OrdinalIgnoreCase);

    private NodeBlueprint Capture(ulong node)
    {
        NodeSnapshot snapshot = _core.Snapshot(_document, node);
        NodeBlueprint[] children = new NodeBlueprint[snapshot.Children.Count];
        for (int index = 0; index < children.Length; index++)
        {
            children[index] = Capture(snapshot.Children[index]);
        }

        return new NodeBlueprint(
            snapshot.Kind,
            snapshot.Name,
            snapshot.Text,
            Attributes(snapshot),
            children);
    }

    private void LoadComponentViews()
    {
        if (_resources is null || _components is null)
        {
            return;
        }

        List<string> links = [];
        CollectComponentLinks(_core.Root(_document), links);
        for (int index = 0; index < links.Count; index++)
        {
            string href = links[index];
            string html = _resources.ReadText(href)
                ?? throw new FileNotFoundException($"Component page '{href}' was not found.");
            string source = ResolveSource(href);
            ulong document = _core.CreateDocument(html, null, source);
            try
            {
                FindComponentDefinition(document, _core.Root(document));
            }
            finally
            {
                _core.DestroyDocument(document);
            }
        }
    }

    private void CollectComponentLinks(ulong node, List<string> links)
    {
        NodeSnapshot snapshot = _core.Snapshot(_document, node);
        Dictionary<string, string> attributes = Attributes(snapshot);
        if (snapshot.Name.Equals("link", StringComparison.OrdinalIgnoreCase)
            && attributes.TryGetValue("rel", out string? rel)
            && rel.Equals("component", StringComparison.OrdinalIgnoreCase)
            && attributes.TryGetValue("href", out string? href))
        {
            links.Add(href);
        }

        for (int index = 0; index < snapshot.Children.Count; index++)
        {
            CollectComponentLinks(snapshot.Children[index], links);
        }
    }

    private void FindComponentDefinition(ulong document, ulong node)
    {
        NodeSnapshot snapshot = _core.Snapshot(document, node);
        Dictionary<string, string> attributes = Attributes(snapshot);
        if (snapshot.Name.Equals("component", StringComparison.OrdinalIgnoreCase)
            && attributes.TryGetValue("name", out string? name))
        {
            for (int index = 0; index < snapshot.Children.Count; index++)
            {
                NodeSnapshot child = _core.Snapshot(document, snapshot.Children[index]);
                if (!child.Name.Equals("template", StringComparison.OrdinalIgnoreCase))
                {
                    continue;
                }

                NodeBlueprint[] content = new NodeBlueprint[child.Children.Count];
                for (int contentIndex = 0; contentIndex < content.Length; contentIndex++)
                {
                    content[contentIndex] = Capture(document, child.Children[contentIndex]);
                }

                _componentViews[name] = content;
                return;
            }
        }

        for (int index = 0; index < snapshot.Children.Count; index++)
        {
            FindComponentDefinition(document, snapshot.Children[index]);
        }
    }

    private NodeBlueprint Capture(ulong document, ulong node)
    {
        NodeSnapshot snapshot = _core.Snapshot(document, node);
        NodeBlueprint[] children = new NodeBlueprint[snapshot.Children.Count];
        for (int index = 0; index < children.Length; index++)
        {
            children[index] = Capture(document, snapshot.Children[index]);
        }

        return new NodeBlueprint(snapshot.Kind, snapshot.Name, snapshot.Text, Attributes(snapshot), children);
    }

    private string ResolveSource(string href)
    {
        if (_source is null || !Uri.TryCreate(_source, UriKind.Absolute, out Uri? baseUri))
        {
            return "memory:/" + href.TrimStart('/', '\\');
        }

        return new Uri(baseUri, href).AbsoluteUri;
    }

    private void Subscribe(object value)
    {
        if (value is not INotifyPropertyChanged && value is not INotifyCollectionChanged)
        {
            return;
        }

        if (_subscriptions.TryGetValue(value, out int count))
        {
            _subscriptions[value] = count + 1;
            return;
        }

        _subscriptions.Add(value, 1);

        if (value is INotifyPropertyChanged notifier)
        {
            notifier.PropertyChanged += ModelChanged;
        }

        if (value is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged += CollectionChanged;
        }
    }

    private void Unsubscribe(object value)
    {
        if (!_subscriptions.TryGetValue(value, out int count))
        {
            return;
        }

        if (count > 1)
        {
            _subscriptions[value] = count - 1;
            return;
        }

        _subscriptions.Remove(value);
        if (value is INotifyPropertyChanged notifier)
        {
            notifier.PropertyChanged -= ModelChanged;
        }

        if (value is INotifyCollectionChanged collection)
        {
            collection.CollectionChanged -= CollectionChanged;
        }
    }

    private void ModelChanged(object? sender, PropertyChangedEventArgs args) => MarkDirty();

    private void CollectionChanged(object? sender, NotifyCollectionChangedEventArgs args) => MarkDirty();

    private void MarkDirty()
    {
        _dirty = true;
        _invalidated();
    }

    private void RemoveEvents(ulong node)
    {
        NodeSnapshot snapshot = _core.Snapshot(_document, node);
        for (uint kind = 0; kind <= 5; kind++)
        {
            _events.Remove(new EventKey(node, kind));
        }

        for (int index = 0; index < snapshot.Children.Count; index++)
        {
            RemoveEvents(snapshot.Children[index]);
        }

        _parentByNode.Remove(node);
    }

    private static Dictionary<string, string> Attributes(NodeSnapshot snapshot)
    {
        Dictionary<string, string> result = new(StringComparer.OrdinalIgnoreCase);
        for (int index = 0; index < snapshot.Attributes.Count; index++)
        {
            KeyValuePair<string, string> attribute = snapshot.Attributes[index];
            result[attribute.Key] = attribute.Value;
        }

        return result;
    }

    private sealed class ValueBinding(
        BindingSet owner,
        ulong node,
        string? attribute,
        Template template,
        object root,
        Scope? scope)
    {
        private string? _last;
        private bool _hasValue;

        public bool Refresh()
        {
            EvaluationContext context = new(root, scope, owner._converters);
            object? single = template.Single?.Expression.Evaluate(context);
            int start = owner._buffer.Length;
            template.AppendTo(context, owner._buffer);
            string value = new(owner._buffer.AsSpan(start));
            owner._buffer.Truncate(start);

            if (attribute is not null && IsBooleanAttribute(attribute) && template.Single is not null)
            {
                value = Expression.IsTrue(single) ? string.Empty : "\0";
            }

            if (_hasValue && _last == value)
            {
                return false;
            }

            if (attribute is null)
            {
                owner._core.ReplaceText(owner._document, node, value);
            }
            else if (value == "\0")
            {
                owner._core.RemoveAttribute(owner._document, node, attribute);
            }
            else
            {
                owner._core.SetAttribute(owner._document, node, attribute, value);
            }

            _last = value;
            _hasValue = true;
            return true;
        }

        private static bool IsBooleanAttribute(string name) => name.Equals("hidden", StringComparison.OrdinalIgnoreCase)
            || name.Equals("checked", StringComparison.OrdinalIgnoreCase)
            || name.Equals("disabled", StringComparison.OrdinalIgnoreCase)
            || name.Equals("selected", StringComparison.OrdinalIgnoreCase)
            || name.Equals("readonly", StringComparison.OrdinalIgnoreCase)
            || name.Equals("multiple", StringComparison.OrdinalIgnoreCase);
    }

    private sealed class EventBinding(
        Expression expression,
        object root,
        Scope? scope,
        ValueConverters converters,
        bool write = false)
    {
        public void Invoke(string? input)
        {
            EvaluationContext context = new(root, scope, converters);
            if (write && expression is PathExpression path)
            {
                path.TrySet(context, input);
                return;
            }

            Expression commandExpression = expression;
            object? parameter = null;
            if (expression is CallExpression call)
            {
                commandExpression = call.Command;
                parameter = call.Argument?.Evaluate(context);
            }

            if (commandExpression.Evaluate(context) is ICommand command && command.CanExecute(parameter))
            {
                command.Execute(parameter);
            }
        }
    }

    private sealed class EachBinding(
        BindingSet owner,
        ulong parent,
        ulong anchor,
        string variable,
        Expression expression,
        NodeBlueprint[] blueprints,
        double itemHeight,
        object root,
        Scope? parentScope)
    {
        private readonly List<Entry> _entries = [];
        private readonly NodeBlueprint? _virtualBlueprint =
            itemHeight > 0 ? FindVirtualBlueprint(blueprints) : null;
        private List<object?> _items = [];
        private object? _collection;
        private ulong _topSpacer;
        private ulong _topSpacerSize;
        private ulong _bottomSpacer;
        private ulong _bottomSpacerSize;
        private double _topHeight = -1;
        private double _bottomHeight = -1;
        private int _firstItem;
        private int _measuredFirst;
        private int _measuredLast;
        private bool _hasViewportMeasurement;

        public bool Refresh()
        {
            EvaluationContext context = new(root, parentScope, owner._converters);
            object? value = expression.Evaluate(context);
            if (!ReferenceEquals(value, _collection))
            {
                if (_collection is not null)
                {
                    owner.Unsubscribe(_collection);
                }

                _collection = value;
                if (_collection is not null)
                {
                    owner.Subscribe(_collection);
                }
            }

            List<object?> items = [];
            if (value is IEnumerable sequence)
            {
                foreach (object? item in sequence)
                {
                    items.Add(item);
                }
            }

            if (itemHeight > 0)
            {
                return RefreshVirtual(items);
            }

            int sharedCount = Math.Min(items.Count, _entries.Count);
            for (int index = 0; index < sharedCount; index++)
            {
                object? item = items[index];
                object? previous = _entries[index].Scope.Value;
                if (!ReferenceEquals(previous, item))
                {
                    if (previous is not null)
                    {
                        owner.Unsubscribe(previous);
                    }

                    _entries[index].Scope.Value = item;
                    if (item is not null)
                    {
                        owner.Subscribe(item);
                    }
                }
            }

            bool changed = false;
            while (_entries.Count > items.Count)
            {
                RemoveAt(_entries.Count - 1);
                changed = true;
            }

            for (int itemIndex = _entries.Count; itemIndex < items.Count; itemIndex++)
            {
                object? item = items[itemIndex];
                if (item is not null)
                {
                    owner.Subscribe(item);
                }

                Scope scope = new(variable, item, parentScope);
                List<ulong> nodes = [];
                List<ValueBinding> bindings = [];
                for (int blueprintIndex = 0; blueprintIndex < blueprints.Length; blueprintIndex++)
                {
                    ulong node = owner.Clone(blueprints[blueprintIndex]);
                    if (anchor == 0)
                    {
                        owner._core.Append(owner._document, parent, node);
                    }
                    else
                    {
                        owner._core.InsertBefore(owner._document, anchor, node);
                    }

                    nodes.Add(node);
                    owner.ScanNode(node, parent, root, scope, bindings);
                }

                _entries.Add(new Entry(scope, nodes, bindings));
                changed = true;
            }

            return changed;
        }

        public void MeasureViewport()
        {
            _hasViewportMeasurement = false;
            if (itemHeight <= 0 || _topSpacer == 0)
            {
                return;
            }

            int count = _items.Count;
            if (count == 0)
            {
                _measuredFirst = 0;
                _measuredLast = 0;
                _hasViewportMeasurement = true;
                return;
            }

            bool hasTop = owner._core.TryBorderBox(owner._document, _topSpacer, out NativeRect top);
            bool hasBottom = owner._core.TryBorderBox(owner._document, _bottomSpacer, out NativeRect bottom);
            bool useTop = hasTop && HasGeometry(top);
            bool useBottom = hasBottom && HasGeometry(bottom);
            if (!useTop && !useBottom)
            {
                return;
            }

            if (!owner._core.TryScrollport(owner._document, parent, out NativeRect viewport))
            {
                return;
            }

            double listTop = useTop
                ? top.Y
                : bottom.Y + bottom.Height - (count * itemHeight);
            double listBottom = listTop + (count * itemHeight);
            double viewportBottom = viewport.Y + viewport.Height;
            int first;
            int last;
            if (listTop >= viewportBottom)
            {
                first = 0;
                last = 0;
            }
            else if (listBottom <= viewport.Y)
            {
                first = count;
                last = count;
            }
            else
            {
                double offset = Math.Max(0, viewport.Y - listTop);
                first = Math.Clamp((int)Math.Floor(offset / itemHeight) - 2, 0, count);
                last = Math.Clamp(
                    (int)Math.Ceiling((offset + viewport.Height) / itemHeight) + 2,
                    first,
                    count);
            }

            _measuredFirst = first;
            _measuredLast = last;
            _hasViewportMeasurement = true;
        }

        private static bool HasGeometry(NativeRect rect) => rect.X != 0
            || rect.Y != 0
            || rect.Width > 0
            || rect.Height > 0;

        public bool ApplyViewport()
        {
            if (!_hasViewportMeasurement)
            {
                return false;
            }

            _hasViewportMeasurement = false;
            bool changed = Reconcile(_measuredFirst, _measuredLast);
            changed |= SetSpacerHeights(
                _measuredFirst * itemHeight,
                (_items.Count - _measuredLast) * itemHeight);
            return changed;
        }

        private bool RefreshVirtual(List<object?> items)
        {
            _items = items;
            EnsureSpacers();
            int first = Math.Min(_firstItem, items.Count);
            int last = Math.Min(first + _entries.Count, items.Count);
            bool changed = Reconcile(first, last);
            changed |= SetSpacerHeights(first * itemHeight, (items.Count - last) * itemHeight);
            return changed;
        }

        private void EnsureSpacers()
        {
            if (_topSpacer != 0)
            {
                return;
            }

            (_topSpacer, _topSpacerSize) = CreateSpacer();
            (_bottomSpacer, _bottomSpacerSize) = CreateSpacer();
        }

        private (ulong Node, ulong SizeNode) CreateSpacer()
        {
            bool tableRow = _virtualBlueprint!.Name.Equals("tr", StringComparison.OrdinalIgnoreCase);
            ulong node = owner._core.CreateElement(owner._document, tableRow ? "tr" : "div");
            owner._core.SetAttribute(owner._document, node, "aria-hidden", "true");
            owner._parentByNode[node] = parent;
            ulong sizeNode = node;
            if (tableRow)
            {
                sizeNode = owner._core.CreateElement(owner._document, "td");
                owner._core.SetAttribute(
                    owner._document,
                    sizeNode,
                    "colspan",
                    ColumnCount(_virtualBlueprint!).ToString(CultureInfo.InvariantCulture));
                owner._core.Append(owner._document, node, sizeNode);
                owner._parentByNode[sizeNode] = node;
            }

            Insert(node, anchor);
            return (node, sizeNode);
        }

        private bool SetSpacerHeights(double top, double bottom)
        {
            bool changed = SetSpacerHeight(_topSpacer, _topSpacerSize, ref _topHeight, top);
            changed |= SetSpacerHeight(_bottomSpacer, _bottomSpacerSize, ref _bottomHeight, bottom);
            return changed;
        }

        private bool SetSpacerHeight(ulong node, ulong sizeNode, ref double current, double height)
        {
            if (current == height)
            {
                return false;
            }

            current = height;
            string value = height.ToString("0.###", CultureInfo.InvariantCulture);
            if (node == sizeNode)
            {
                owner._core.SetAttribute(
                    owner._document,
                    node,
                    "style",
                    $"display:block;box-sizing:border-box;height:{value}px;min-height:{value}px;max-height:{value}px;overflow:hidden");
            }
            else
            {
                owner._core.SetAttribute(owner._document, node, "style", $"height:{value}px");
                owner._core.SetAttribute(
                    owner._document,
                    sizeNode,
                    "style",
                    $"height:{value}px;padding:0;border:0");
            }

            return true;
        }

        private bool Reconcile(int first, int last)
        {
            bool changed = false;
            if (_entries.Count == 0 || first >= _firstItem + _entries.Count || last <= _firstItem)
            {
                changed = ClearEntries();
                _firstItem = first;
            }

            while (_firstItem < first && _entries.Count > 0)
            {
                RemoveAt(0);
                _firstItem++;
                changed = true;
            }

            while (_firstItem + _entries.Count > last)
            {
                RemoveAt(_entries.Count - 1);
                changed = true;
            }

            while (_firstItem > first)
            {
                _firstItem--;
                ulong before = _entries.Count == 0 ? _bottomSpacer : _entries[0].Nodes[0];
                _entries.Insert(0, CreateVirtualEntry(_items[_firstItem], before));
                changed = true;
            }

            while (_firstItem + _entries.Count < last)
            {
                int index = _firstItem + _entries.Count;
                _entries.Add(CreateVirtualEntry(_items[index], _bottomSpacer));
                changed = true;
            }

            for (int index = 0; index < _entries.Count; index++)
            {
                UpdateEntry(_entries[index], _items[_firstItem + index]);
            }

            return changed;
        }

        private Entry CreateVirtualEntry(object? item, ulong before)
        {
            if (item is not null)
            {
                owner.Subscribe(item);
            }

            Scope scope = new(variable, item, parentScope);
            List<ulong> nodes = [];
            List<ValueBinding> bindings = [];
            ulong node = owner.Clone(_virtualBlueprint!);
            Insert(node, before);
            nodes.Add(node);
            owner.ScanNode(node, parent, root, scope, bindings);

            for (int bindingIndex = 0; bindingIndex < bindings.Count; bindingIndex++)
            {
                bindings[bindingIndex].Refresh();
            }

            return new Entry(scope, nodes, bindings);
        }

        private void Insert(ulong node, ulong before)
        {
            if (before == 0)
            {
                owner._core.Append(owner._document, parent, node);
            }
            else
            {
                owner._core.InsertBefore(owner._document, before, node);
            }
        }

        private void UpdateEntry(Entry entry, object? item)
        {
            object? previous = entry.Scope.Value;
            if (ReferenceEquals(previous, item))
            {
                return;
            }

            if (previous is not null)
            {
                owner.Unsubscribe(previous);
            }

            entry.Scope.Value = item;
            if (item is not null)
            {
                owner.Subscribe(item);
            }
        }

        private bool ClearEntries()
        {
            bool changed = _entries.Count > 0;
            while (_entries.Count > 0)
            {
                RemoveAt(_entries.Count - 1);
            }

            return changed;
        }

        private static NodeBlueprint FindVirtualBlueprint(NodeBlueprint[] items)
        {
            NodeBlueprint? result = null;
            for (int index = 0; index < items.Length; index++)
            {
                NodeBlueprint item = items[index];
                if (item.Kind == 3 && string.IsNullOrWhiteSpace(item.Text))
                {
                    continue;
                }

                if (item.Kind != 1 || result is not null)
                {
                    throw new InvalidOperationException("virtualize requires exactly one element child.");
                }

                result = item;
            }

            return result
                ?? throw new InvalidOperationException("virtualize requires exactly one element child.");
        }

        private static int ColumnCount(NodeBlueprint row)
        {
            int count = 0;
            for (int index = 0; index < row.Children.Length; index++)
            {
                NodeBlueprint child = row.Children[index];
                if (child.Kind == 1
                    && (child.Name.Equals("td", StringComparison.OrdinalIgnoreCase)
                        || child.Name.Equals("th", StringComparison.OrdinalIgnoreCase)))
                {
                    count++;
                }
            }

            return Math.Max(1, count);
        }

        private void RemoveAt(int index)
        {
            Entry entry = _entries[index];
            if (entry.Scope.Value is not null)
            {
                owner.Unsubscribe(entry.Scope.Value);
            }

            for (int bindingIndex = 0; bindingIndex < entry.Bindings.Count; bindingIndex++)
            {
                owner._values.Remove(entry.Bindings[bindingIndex]);
            }

            for (int nodeIndex = 0; nodeIndex < entry.Nodes.Count; nodeIndex++)
            {
                owner.RemoveEvents(entry.Nodes[nodeIndex]);
                owner._core.Remove(owner._document, entry.Nodes[nodeIndex]);
            }

            _entries.RemoveAt(index);
        }

        private sealed record Entry(Scope Scope, List<ulong> Nodes, List<ValueBinding> Bindings);
    }

    private sealed record NodeBlueprint(
        uint Kind,
        string Name,
        string Text,
        Dictionary<string, string> Attributes,
        NodeBlueprint[] Children);

    private readonly record struct EventKey(ulong Node, uint Kind);
}
