using Domleaf.Interop;

namespace Domleaf;

/// <summary>
/// An element or text node borrowed from a Document callback. Deleted nodes cannot be used.
/// Attribute operations require an element; invalid selectors and tree operations throw DomleafException.
/// </summary>
public sealed unsafe class Node : IEquatable<Node>
{
    private readonly Document _document;
    private readonly ulong _id;

    internal Node(Document document, ulong id)
    {
        _document = document;
        _id = id;
    }

    /// <summary>Compares node identity within one document callback, even after the callback ends.</summary>
    public bool Equals(Node? other) =>
        other is not null && ReferenceEquals(_document, other._document) && _id == other._id;

    public override bool Equals(object? obj) => obj is Node other && Equals(other);

    public override int GetHashCode() => HashCode.Combine(_document, _id);

    public static bool operator ==(Node? left, Node? right) =>
        ReferenceEquals(left, right) || (left is not null && left.Equals(right));

    public static bool operator !=(Node? left, Node? right) => !(left == right);

    /// <summary>The element tag, or an empty string for a text node.</summary>
    public string TagName
    {
        get
        {
            NativeBytes bytes = default;
            NativeCore.Check(NativeMethods.DomTag(_document.Handle, _id, &bytes));
            return Document.ReadText(bytes);
        }
    }

    public string Text
    {
        get
        {
            NativeBytes bytes = default;
            NativeCore.Check(NativeMethods.DomGetText(_document.Handle, _id, &bytes));
            return Document.ReadText(bytes);
        }
        set
        {
            ArgumentNullException.ThrowIfNull(value);
            using Utf8String text = new(value);
            NativeCore.Check(NativeMethods.DomSetText(_document.Handle, _id, text.View));
        }
    }

    public Node? Parent
    {
        get
        {
            ulong node = 0;
            NativeCore.Check(NativeMethods.DomParent(_document.Handle, _id, &node));
            return node == 0 ? null : new Node(_document, node);
        }
    }

    public IReadOnlyList<Node> Children
    {
        get
        {
            NativeNodes nodes = default;
            NativeCore.Check(NativeMethods.DomChildren(_document.Handle, _id, &nodes));
            return _document.ReadNodes(nodes);
        }
    }

    public Node? QuerySelector(string selector) => _document.Query(_id, selector, true).FirstOrDefault();

    public IReadOnlyList<Node> QuerySelectorAll(string selector) => _document.Query(_id, selector, false);

    public string? GetAttribute(string name)
    {
        ArgumentNullException.ThrowIfNull(name);
        using Utf8String text = new(name);
        NativeBytes bytes = default;
        byte found = 0;
        NativeCore.Check(NativeMethods.DomGetAttribute(_document.Handle, _id, text.View, &bytes, &found));
        string value = Document.ReadText(bytes);
        return found == 0 ? null : value;
    }

    public void SetAttribute(string name, string value)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(value);
        using Utf8String attribute = new(name);
        using Utf8String text = new(value);
        NativeCore.Check(NativeMethods.DomSetAttribute(_document.Handle, _id, attribute.View, text.View));
    }

    public void RemoveAttribute(string name)
    {
        ArgumentNullException.ThrowIfNull(name);
        using Utf8String text = new(name);
        NativeCore.Check(NativeMethods.DomRemoveAttribute(_document.Handle, _id, text.View));
    }

    /// <summary>Moves a node before another child, or appends it when before is null. All nodes must belong to this callback's document.</summary>
    public void Insert(Node child, Node? before = null)
    {
        ArgumentNullException.ThrowIfNull(child);
        nint document = _document.Handle;
        if (!ReferenceEquals(_document, child._document) || (before is not null && !ReferenceEquals(_document, before._document)))
        {
            throw new ArgumentException("All nodes must belong to the same document callback.");
        }

        NativeCore.Check(NativeMethods.DomInsert(document, _id, child._id, before?._id ?? 0));
    }

    public void Remove() => NativeCore.Check(NativeMethods.DomRemove(_document.Handle, _id));

    public void Focus() => NativeCore.Check(NativeMethods.DomFocus(_document.Handle, _id));

    /// <summary>Geometry in CSS pixels from the most recent layout.</summary>
    public Rect Bounds
    {
        get
        {
            NativeRect rect = default;
            NativeCore.Check(NativeMethods.DomRect(_document.Handle, _id, &rect));
            return new Rect(rect.X, rect.Y, rect.Width, rect.Height);
        }
    }

    public Point ScrollPosition
    {
        get
        {
            NativePoint point = default;
            NativeCore.Check(NativeMethods.DomScrollPosition(_document.Handle, _id, &point));
            return new Point(point.X, point.Y);
        }
    }

    public void ScrollTo(double x, double y) => NativeCore.Check(NativeMethods.DomScrollTo(_document.Handle, _id, x, y));

    public void ScrollIntoView() => NativeCore.Check(NativeMethods.DomScrollIntoView(_document.Handle, _id));
}