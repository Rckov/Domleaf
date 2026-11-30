using Domleaf.Interop;

namespace Domleaf.Dom;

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

    /// <summary>
    /// Compares node identity within one document callback, even after the callback ends.
    /// </summary>
    /// <param name="other">Node to compare with this handle.</param>
    /// <returns>True if the handles identify the same node in the same document.</returns>
    public bool Equals(Node? other)
    {
        return other is not null && ReferenceEquals(_document, other._document) && _id == other._id;
    }

    /// <summary>
    /// Compares document and node identity.
    /// </summary>
    /// <param name="obj">Object to compare with this node.</param>
    /// <returns>True if the handles identify the same node in the same document.</returns>
    public override bool Equals(object? obj)
    {
        return obj is Node other && Equals(other);
    }

    /// <summary>
    /// Computes a hash from document and node identity.
    /// </summary>
    /// <returns>A hash suitable for collections that compare nodes by identity.</returns>
    public override int GetHashCode()
    {
        return HashCode.Combine(_document, _id);
    }

    /// <summary>
    /// Tests whether two handles identify the same node.
    /// </summary>
    /// <param name="left">First node handle.</param>
    /// <param name="right">Second node handle.</param>
    /// <returns>True if both operands are null or identify the same node.</returns>
    public static bool operator ==(Node? left, Node? right) =>
        ReferenceEquals(left, right) || (left is not null && left.Equals(right));

    /// <summary>
    /// Tests whether two handles identify different nodes.
    /// </summary>
    /// <param name="left">First node handle.</param>
    /// <param name="right">Second node handle.</param>
    /// <returns>True if the operands represent different nodes or exactly one is null.</returns>
    public static bool operator !=(Node? left, Node? right) => !(left == right);

    /// <summary>
    /// The element tag, or an empty string for a text node.
    /// </summary>
    public string TagName
    {
        get
        {
            NativeBytes bytes = default;
            NativeCore.Check(NativeMethods.DomTag(_document.Handle, _id, &bytes));
            return Document.ReadText(bytes);
        }
    }

    /// <summary>
    /// Text content of this node.
    /// </summary>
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

    /// <summary>
    /// Parent node, or null if the node has no parent.
    /// </summary>
    public Node? Parent
    {
        get
        {
            ulong node = 0;
            NativeCore.Check(NativeMethods.DomParent(_document.Handle, _id, &node));
            return node == 0 ? null : new Node(_document, node);
        }
    }

    /// <summary>
    /// Snapshot of the node's children in document order.
    /// </summary>
    public IReadOnlyList<Node> Children
    {
        get
        {
            NativeNodes nodes = default;
            NativeCore.Check(NativeMethods.DomChildren(_document.Handle, _id, &nodes));
            return _document.ReadNodes(nodes);
        }
    }

    /// <summary>
    /// Finds the first match for a CSS selector.
    /// </summary>
    /// <param name="selector">CSS selector to match.</param>
    /// <returns>The first matching node, or null if there is no match.</returns>
    public Node? QuerySelector(string selector)
    {
        return _document.Query(_id, selector, true).FirstOrDefault();
    }

    /// <summary>
    /// Collects matches for a CSS selector in document order.
    /// </summary>
    /// <param name="selector">CSS selector to match.</param>
    /// <returns>A snapshot of the matching handles, empty when there are no matches.</returns>
    public IReadOnlyList<Node> QuerySelectorAll(string selector)
    {
        return _document.Query(_id, selector, false);
    }

    /// <summary>
    /// Reads an attribute by name.
    /// </summary>
    /// <param name="name">Attribute name.</param>
    /// <returns>The attribute text, or null if the attribute is absent.</returns>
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

    /// <summary>
    /// Sets or replaces an attribute.
    /// </summary>
    /// <param name="name">Attribute name.</param>
    /// <param name="value">Value to assign.</param>
    public void SetAttribute(string name, string value)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(value);
        using Utf8String attribute = new(name);
        using Utf8String text = new(value);
        NativeCore.Check(NativeMethods.DomSetAttribute(_document.Handle, _id, attribute.View, text.View));
    }

    /// <summary>
    /// Removes the named attribute if present.
    /// </summary>
    /// <param name="name">Attribute name.</param>
    public void RemoveAttribute(string name)
    {
        ArgumentNullException.ThrowIfNull(name);
        using Utf8String text = new(name);
        NativeCore.Check(NativeMethods.DomRemoveAttribute(_document.Handle, _id, text.View));
    }

    /// <summary>
    /// Moves a node before another child, or appends it when before is null. All nodes must belong to this callback's document.
    /// </summary>
    /// <param name="child">Node to insert into this node.</param>
    /// <param name="before">Existing child to insert before, or null to append.</param>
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

    /// <summary>
    /// Removes this node and its subtree from the document.
    /// </summary>
    public void Remove()
    {
        NativeCore.Check(NativeMethods.DomRemove(_document.Handle, _id));
    }

    /// <summary>
    /// Moves keyboard focus to this node if it can receive focus.
    /// </summary>
    public void Focus()
    {
        NativeCore.Check(NativeMethods.DomFocus(_document.Handle, _id));
    }

    /// <summary>
    /// Geometry in CSS pixels from the most recent layout.
    /// </summary>
    public Rect Bounds
    {
        get
        {
            NativeRect rect = default;
            NativeCore.Check(NativeMethods.DomRect(_document.Handle, _id, &rect));
            return new Rect(rect.X, rect.Y, rect.Width, rect.Height);
        }
    }

    /// <summary>
    /// Current scroll offset in CSS pixels.
    /// </summary>
    public Point ScrollPosition => _document.GetScrollPosition(_id);

    /// <summary>
    /// Sets the horizontal and vertical scroll offsets in CSS pixels.
    /// </summary>
    /// <param name="x">Horizontal scroll offset in CSS pixels.</param>
    /// <param name="y">Vertical scroll offset in CSS pixels.</param>
    public void ScrollTo(double x, double y)
    {
        NativeCore.Check(NativeMethods.DomScrollTo(_document.Handle, _id, x, y));
    }

    /// <summary>
    /// Scrolls the containing view to show this node.
    /// </summary>
    public void ScrollIntoView()
    {
        NativeCore.Check(NativeMethods.DomScrollIntoView(_document.Handle, _id));
    }
}
