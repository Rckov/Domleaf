using System.ComponentModel;
using System.Diagnostics;
using Domleaf.Handbook.Services;
using Domleaf.Handbook.ViewModels;
using Domleaf.Handbook.Views;
using Domleaf.Windowing;

namespace Domleaf.Handbook;

internal sealed class Program
{
    private readonly Window _window;
    private readonly HandbookView _view;

    [STAThread]
    private static void Main()
    {
        #region Startup

        using Application application = new();
        _ = new Program(application);
        application.Run();

        #endregion
    }

    private Program(Application application)
    {
        SettingsService settingsService = new(Path.Combine(AppContext.BaseDirectory, "settings.json"));
        SettingsViewModel settings = new(settingsService);
        settings.ReducedMotion = application.Preferences.Current.ReducedMotion != false;
        application.Preferences.Changed += (_, preferences) =>
        {
            settings.ReducedMotion = preferences.ReducedMotion != false;
        };
        HandbookViewModel handbook = new(settings);
        _view = new(handbook);

        #region OpenWindow

        _window = application.OpenWindow(new WindowOptions
        {
            Page = "Views/Handbook.html",
            Title = "Domleaf Handbook",
            Chrome = WindowChrome.Custom,
            ClientSize = new(1200, 820),
            MinClientSize = new(720, 480),
            DataContext = _view
        });

        #endregion

        application.AddComponent("code-pane", _ => new CodePane(_window.Clipboard));

        handbook.PageChanged += OnPageChanged;
        handbook.PropertyChanged += OnPropertyChanged;
    }

    private async void OnPageChanged()
    {
        await _view.PositionArticleAsync(_window);
    }

    private async void OnPropertyChanged(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(HandbookViewModel.SettingsOpen))
        {
            await _view.FocusSettingsAsync(_window);
        }
    }
}
