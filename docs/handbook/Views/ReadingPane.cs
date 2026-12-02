using Domleaf.Dom;
namespace Domleaf.Handbook.Views;

internal static class ReadingPane
{
    internal static bool TryScrollToSection(Document document, string? key)
    {
        if (document.QuerySelector("#reading") is not { } pane)
        {
            return false;
        }

        if (key is null)
        {
            pane.ScrollTo(0, 0);
            return true;
        }

        if (pane.QuerySelector(".page") is not { } page ||
            page.QuerySelector($"#section-{key}") is not { } section ||
            section.Bounds is not { Height: > 0 } bounds)
        {
            return false;
        }

        pane.ScrollTo(pane.ScrollPosition.X, bounds.Y - page.Bounds.Y);
        return true;
    }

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

    private static bool Unmodified(DomEvent e)
    {
        return (e.Modifiers & (EventModifiers.Alt | EventModifiers.Control | EventModifiers.Meta | EventModifiers.Shift | EventModifiers.AltGraph)) == 0;
    }

    internal static void ScrollPage(DomEvent e)
    {
        if (e.DefaultPrevented || !Unmodified(e) || e.Key is not ("PageUp" or "PageDown" or "Home" or "End"))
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

    internal static void ShowKeyboardFocus(DomEvent e)
    {
        if (e.Key is "Tab" or "ArrowUp" or "ArrowDown" or "ArrowLeft" or "ArrowRight" or "Home" or "End" or "PageUp" or "PageDown" or "Escape" or "Enter" or " ")
        {
            e.Document.QuerySelector("body[data-pointer-focus]")?.RemoveAttribute("data-pointer-focus");
        }
    }

    internal static void ScrollCode(DomEvent e)
    {
        ShowKeyboardFocus(e);
        if (e.CurrentTarget is not { } pane || !Unmodified(e))
        {
            return;
        }

        (double X, double Y)? delta = e.Key switch
        {
            "ArrowLeft" => (-40, 0),
            "ArrowRight" => (40, 0),
            "ArrowUp" => (0, -21),
            "ArrowDown" => (0, 21),
            "PageUp" => (0, -pane.Bounds.Height),
            "PageDown" => (0, pane.Bounds.Height),
            _ => null
        };
        if (delta is { } step)
        {
            e.PreventDefault();
            (double x, double y) = pane.ScrollPosition;
            pane.ScrollTo(Math.Max(0, x + step.X), Math.Max(0, y + step.Y));
        }
    }
}