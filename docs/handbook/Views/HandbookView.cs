using System.Diagnostics;
using Domleaf.Binding;
using Domleaf.Dom;
using Domleaf.Handbook.ViewModels;
using Domleaf.Windowing;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class HandbookView(HandbookViewModel model)
{
    private int _navigation;

    private double? _dragOffset;

    public Action<DomEvent> BeginSidebarResize => e =>
    {
        if ((e.Buttons & 1) != 0 && e.Document.QuerySelector("#sidebar") is { } sidebar)
        {
            _dragOffset = e.ClientX - sidebar.Bounds.Width;
            e.PreventDefault();
        }
    };

    public Action<DomEvent> ResizeSidebar => e =>
    {
        if (_dragOffset is not { } offset) return;
        if ((e.Buttons & 1) == 0 || !Model.MenuExpanded || Model.SettingsOpen)
        {
            _dragOffset = null;
            return;
        }
        if (e.Document.QuerySelector("#sidebar") is { } sidebar)
        {
            SetSidebarWidth(sidebar, e.ClientX - offset);
        }
    };

    public Action<DomEvent> EndSidebarResize => _ => _dragOffset = null;

    public Action<DomEvent> AdjustSidebar => e =>
    {
        if (e.Key is not ("ArrowLeft" or "ArrowRight") || e.Document.QuerySelector("#sidebar") is not { } sidebar) return;
        SetSidebarWidth(sidebar, sidebar.Bounds.Width + (e.Key == "ArrowLeft" ? -8 : 8));
        e.PreventDefault();
    };

    private static void SetSidebarWidth(Node sidebar, double width)
    {
        if (sidebar.Parent is { } workspace)
        {
            int pixels = (int)Math.Clamp(width, 128, Math.Max(128, workspace.Bounds.Width * 0.55));
            sidebar.SetAttribute("style", $"width: {pixels}px");
        }
    }

    public HandbookViewModel Model { get; } = model;
    public SettingsViewModel Settings => Model.Settings;
    public Action<DomEvent> RevealFocus { get; } = e =>
    {
        if (!model.SettingsOpen)
        {
            ReadingPane.RevealFocus(e);
        }
    };
    public Action<DomEvent> HandlePointerDown { get; } = e =>
        e.CurrentTarget?.SetAttribute("data-pointer-focus", "");

    public Action<DomEvent> HandleKeyDown { get; } = e =>
    {
        ReadingPane.ShowKeyboardFocus(e);
        if (model.SettingsOpen)
        {
            PreferencesDialog.HandleKeyDown(e, model);
        }
        else
        {
            ReadingPane.ScrollPage(e);
        }
    };

    public Action<DomEvent> KeepDialogFocus { get; } = e =>
    {
        if (model.SettingsOpen)
        {
            PreferencesDialog.KeepFocus(e);
        }
    };

    public Action<DomEvent> JumpToSection { get; } = e =>
    {
        if (e.CurrentTarget?.GetAttribute("data-section") is { Length: > 0 } key)
        {
            ReadingPane.TryScrollToSection(e.Document, key);
        }
    };

    internal Task PositionArticleAsync(Window window)
    {
        int request = ++_navigation;
        string page = Model.Page;
        return UpdateAfterLayoutAsync(window, () => request == _navigation && Model.Page == page && !Model.SettingsOpen,
            document => ReadingPane.TryScrollToSection(document, null), "SectionUnavailable");
    }

    internal Task FocusSettingsAsync(Window window)
    {
        bool opening = Model.SettingsOpen;
        return UpdateAfterLayoutAsync(window, () => Model.SettingsOpen == opening, document =>
        {
            if (!opening && document.QuerySelector("#preferences-dialog") is not null)
            {
                return false;
            }

            var target = document.QuerySelector(opening ? "#settings-close" : "#settings-trigger");
            if (target is null || target.Bounds.Height == 0)
            {
                return false;
            }

            target.Focus();
            return true;
        }, "SettingsFocusUnavailable");
    }

    private async Task UpdateAfterLayoutAsync(
        Window window,
        Func<bool> isCurrent,
        Func<Document, bool> tryUpdate,
        string errorKey)
    {
        long start = Stopwatch.GetTimestamp();
        int delay = 16;
        try
        {
            while (window.IsOpen && isCurrent())
            {
                if (await window.UpdateDomAsync(document => !isCurrent() || tryUpdate(document)))
                {
                    return;
                }

                if (Stopwatch.GetElapsedTime(start) >= TimeSpan.FromSeconds(3))
                {
                    if (isCurrent())
                    {
                        Model.Problem = Settings.Ui[errorKey];
                    }
                    return;
                }

                await Task.Delay(delay);
                delay = Math.Min(delay * 2, 128);
            }
        }
        catch (DomleafOperationCanceledException error) when (error.Reason is CancellationReason.OwnerClosed or CancellationReason.ApplicationStopping)
        {
        }
        catch (DomleafException error)
        {
            Model.Problem = error.Message;
        }
    }
}