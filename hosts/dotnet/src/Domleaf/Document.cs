using System.Text;
using Domleaf.Interop;

namespace Domleaf;

/// <summary>
/// DOM access on the UI thread during an event or UpdateDom callback. The document and its nodes
/// expire when that callback returns. Queries return snapshots; new nodes do not compile bindings.
/// Imperative changes do not write the model and may be overwritten by a binding refresh.
/// </summary>
public sealed unsafe class Document
{
    private readonly int _threadId = Environment.CurrentManagedThreadId;
    private nint _handle;

    internal Document(nint handle) => _handle = handle;

    internal nint Handle
    {
        get
        {
            if (Environment.CurrentManagedThreadId != _threadId)
            {
                throw new InvalidOperationException("The document must be used on its UI thread.");
            }

            if (_handle == 0)
            {
                throw new InvalidOperationException("The document callback has ended.");
            }

            return _handle;
        }
    }

    internal void End() => _handle = 0;

    public Node? QuerySelector(string selector) => Query(0, selector, true).FirstOrDefault();

    public IReadOnlyList<Node> QuerySelectorAll(string selector) => Query(0, selector, false);

    /// <summary>Creates a detached element. Insert it before the callback returns to keep it.</summary>
    public Node CreateElement(string name)
    {
        ArgumentException.ThrowIfNullOrEmpty(name);
        using Utf8String text = new(name);
        ulong node = 0;
        NativeCore.Check(NativeMethods.DomCreateElement(Handle, text.View, &node));
        return new Node(this, node);
    }

    /// <summary>Creates a detached text node. Insert it before the callback returns to keep it.</summary>
    public Node CreateText(string value)
    {
        ArgumentNullException.ThrowIfNull(value);
        using Utf8String text = new(value);
        ulong node = 0;
        NativeCore.Check(NativeMethods.DomCreateText(Handle, text.View, &node));
        return new Node(this, node);
    }

    public void ClearFocus() => NativeCore.Check(NativeMethods.DomFocus(Handle, 0));

    public Point ScrollPosition => GetScrollPosition(0);

    public void ScrollTo(double x, double y) => NativeCore.Check(NativeMethods.DomScrollTo(Handle, 0, x, y));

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