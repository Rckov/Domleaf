namespace Domleaf.Handbook;

internal static class ReadingPane
{
    internal static void RevealFocus(DomEvent e)
    {
        if (e.CurrentTarget is not { } pane || e.Target is not { } target || target == pane)
        {
            return;
        }

        Rect viewport = pane.Bounds;
        Rect item = target.Bounds;
        Point scroll = pane.ScrollPosition;
        double top = item.Y + target.ScrollPosition.Y - viewport.Y;
        double bottomAligned = top + item.Height - viewport.Height;
        double y = Math.Clamp(scroll.Y, Math.Min(top, bottomAligned), Math.Max(top, bottomAligned));
        if (Math.Abs(y - scroll.Y) >= 1)
        {
            pane.ScrollTo(scroll.X, Math.Max(0, y));
        }
    }

    internal static void ScrollPage(DomEvent e)
    {
        if (!Keyboard.Unmodified(e) || e.Key is not ("PageUp" or "PageDown" or "Home" or "End"))
        {
            return;
        }

        if (e.Target?.TagName is "input" or "textarea" or "list-box" or "combo-box" or "tree-view" or "tab-item")
        {
            return;
        }

        if (e.Document.QuerySelector("#reading") is not { } pane)
        {
            return;
        }

        Point scroll = pane.ScrollPosition;
        double y = e.Key switch
        {
            "PageUp" => scroll.Y - pane.Bounds.Height,
            "PageDown" => scroll.Y + pane.Bounds.Height,
            "End" => e.Document.QuerySelector(".page")?.Bounds.Height ?? scroll.Y,
            _ => 0
        };
        e.PreventDefault();
        pane.ScrollTo(scroll.X, Math.Max(0, y));
    }
}