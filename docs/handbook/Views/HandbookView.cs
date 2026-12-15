using System.Diagnostics;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Binding;
using Domleaf.Dom;
using Domleaf.Handbook.ViewModels;
using Domleaf.Windowing;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class HandbookView(HandbookViewModel model, IAsyncRelayCommand showQuestion)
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
        if (_dragOffset is not { } offset)
        {
            return;
        }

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
        if (e.Key is not ("ArrowLeft" or "ArrowRight") || e.Document.QuerySelector("#sidebar") is not { } sidebar)
        {
            return;
        }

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
    public IAsyncRelayCommand ShowQuestionCommand { get; } = showQuestion;
    public SettingsViewModel Settings => Model.Settings;
    public Action<DomEvent> RevealFocus
    {
        get;
    } = e =>
    {
        if (!model.SettingsOpen)
        {
            ReadingPane.RevealFocus(e);
        }
    };
    public Action<DomEvent> HandlePointerDown
    {
        get;
    } = e =>
        e.CurrentTarget?.SetAttribute("data-pointer-focus", "");

    public Action<DomEvent> HandleKeyDown
    {
        get;
    } = e =>
    {
        ReadingPane.ShowKeyboardFocus(e);
        if (model.SettingsOpen)
        {
            if (e.Key == "Escape" && !e.DefaultPrevented &&
                e.Document.QuerySelector("combo-box[open], menu-list[open], context-menu[open]") is null)
            {
                e.PreventDefault();
                model.CloseSettingsCommand.Execute(null);
            }
        }
        else
        {
            ReadingPane.ScrollPage(e);
        }
    };

    public Action<DomEvent> OpenSettings
    {
        get;
    } = e =>
    {
        e.PreventDefault();
        if (!model.SettingsOpen && e.CurrentTarget is { } trigger)
        {
            trigger.Focus();
            model.ShowSettingsCommand.Execute(null);
        }
    };

    public Action<DomEvent> JumpToSection
    {
        get;
    } = e =>
    {
        if (e.CurrentTarget?.GetAttribute("data-section") is { Length: > 0 } key)
        {
            if (ReadingPane.TryScrollToSection(e.Document, key))
            {
                e.PreventDefault();
            }
        }
    };

    internal async Task PositionArticleAsync(Window window)
    {
        int request = ++_navigation;
        string page = Model.Page;
        bool IsCurrent() => request == _navigation && Model.Page == page && !Model.SettingsOpen;

        long start = Stopwatch.GetTimestamp();
        int delay = 16;
        try
        {
            while (window.IsOpen && IsCurrent())
            {
                if (await window.UpdateDomAsync(document => !IsCurrent() || ReadingPane.TryScrollToSection(document, null)))
                {
                    return;
                }

                if (Stopwatch.GetElapsedTime(start) >= TimeSpan.FromSeconds(3))
                {
                    if (IsCurrent())
                    {
                        Model.Problem = Settings.Ui["SectionUnavailable"];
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