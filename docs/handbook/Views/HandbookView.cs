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