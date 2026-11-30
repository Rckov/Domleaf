using System.Text;
using Domleaf.Interop;

namespace Domleaf.Dom;

/// <summary>
/// DOM access on the UI thread during an event or UpdateDom callback. The document and its nodes
/// expire when that callback returns. Queries return snapshots; new nodes do not compile bindings.
/// Imperative changes do not write the model and may be overwritten by a binding refresh.
/// </summary>
public sealed unsafe class Document
{
    private readonly int _threadId = Environment.CurrentManagedThreadId;

    internal Document(nint handle) => Handle = handle;

    internal nint Handle
    {
        get
        {
            if (Environment.CurrentManagedThreadId != _threadId)
            {
                throw new InvalidOperationException("The document must be used on its UI thread.");
            }

            return field != 0 ? field : throw new InvalidOperationException("The document callback has ended.");
        }

        private set;
    }

    internal void End()
    {
        Handle = 0;
    }

    /// <summary>
    /// Finds the first match for a CSS selector.
    /// </summary>
    /// <param name="selector">CSS selector to match.</param>
    /// <returns>The first matching node, or null if there is no match.</returns>
    public Node? QuerySelector(string selector)
    {
        return Query(0, selector, true).FirstOrDefault();
    }

    /// <summary>
    /// Collects matches for a CSS selector in document order.
    /// </summary>
    /// <param name="selector">CSS selector to match.</param>
    /// <returns>A snapshot of the matching handles, empty when there are no matches.</returns>
    public IReadOnlyList<Node> QuerySelectorAll(string selector)
    {
        return Query(0, selector, false);
    }

    /// <summary>
    /// Creates a detached element. Insert it before the callback returns to keep it.
    /// </summary>
    /// <param name="name">HTML tag name.</param>
    /// <returns>The detached element in this document.</returns>
    public Node CreateElement(string name)
    {
        ArgumentException.ThrowIfNullOrEmpty(name);
        using Utf8String text = new(name);
        ulong node = 0;
        NativeCore.Check(NativeMethods.DomCreateElement(Handle, text.View, &node));
        return new Node(this, node);
    }

    /// <summary>
    /// Creates a detached text node. Insert it before the callback returns to keep it.
    /// </summary>
    /// <param name="value">Literal text for the new node.</param>
    /// <returns>The detached text node in this document.</returns>
    public Node CreateText(string value)
    {
        ArgumentNullException.ThrowIfNull(value);
        using Utf8String text = new(value);
        ulong node = 0;
        NativeCore.Check(NativeMethods.DomCreateText(Handle, text.View, &node));
        return new Node(this, node);
    }

    /// <summary>
    /// Clears keyboard focus in the document.
    /// </summary>
    public void ClearFocus()
    {
        NativeCore.Check(NativeMethods.DomFocus(Handle, 0));
    }

    /// <summary>
    /// Current scroll offset in CSS pixels.
    /// </summary>
    public Point ScrollPosition => GetScrollPosition(0);

    /// <summary>
    /// Sets the horizontal and vertical scroll offsets in CSS pixels.
    /// </summary>
    /// <param name="x">Horizontal scroll offset in CSS pixels.</param>
    /// <param name="y">Vertical scroll offset in CSS pixels.</param>
    public void ScrollTo(double x, double y)
    {
        NativeCore.Check(NativeMethods.DomScrollTo(Handle, 0, x, y));
    }

    internal Point GetScrollPosition(ulong node)
    {
        NativePoint point = default;
        NativeCore.Check(NativeMethods.DomScrollPosition(Handle, node, &point));
        return new Point(point.X, point.Y);
    }

    internal Node[] Query(ulong root, string selector, bool firstOnly)
    {
        ArgumentNullException.ThrowIfNull(selector);
        using Utf8String text = new(selector);
        NativeNodes nodes = default;
        NativeCore.Check(NativeMethods.DomQuery(Handle, root, text.View, firstOnly ? (byte)1 : (byte)0, &nodes));
        return ReadNodes(nodes);
    }

    internal Node[] ReadNodes(NativeNodes nodes)
    {
        try
        {
            Node[] result = new Node[checked((int)nodes.Length)];
            for (int index = 0; index < result.Length; index++)
            {
                result[index] = new Node(this, nodes.Data[index]);
            }

            return result;
        }
        finally
        {
            NativeMethods.FreeNodes(nodes);
        }
    }

    internal static string ReadText(NativeBytes bytes)
    {
        try
        {
            return bytes.Length == 0 ? string.Empty : Encoding.UTF8.GetString(bytes.Data, checked((int)bytes.Length));
        }
        finally
        {
            NativeMethods.FreeBytes(bytes);
        }
    }
}
