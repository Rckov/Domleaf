using System.Diagnostics;
using Domleaf.Handbook.Services;
using Domleaf.Handbook.ViewModels;
using Domleaf.Handbook.Views;
using Domleaf.Windowing;

namespace Domleaf.Handbook;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new();
        SettingsService settingsService = new(Path.Combine(AppContext.BaseDirectory, "settings.json"));
        SettingsViewModel settings = new(settingsService);
        settings.ReducedMotion = application.Preferences.Current.ReducedMotion != false;
        application.Preferences.Changed += (_, preferences) =>
            settings.ReducedMotion = preferences.ReducedMotion != false;
        HandbookViewModel handbook = new(settings);
        HandbookView view = new(handbook);
        Window window = application.OpenWindow(new WindowOptions
        {
            Page = "Views/Handbook.html",
            Title = "Domleaf Handbook",
            Chrome = WindowChrome.Custom,
            ClientSize = new(1200, 820),
            MinClientSize = new(720, 480),
            DataContext = view
        });

        handbook.Dialogs = window.Dialogs;
        application.AddComponent("code-pane", _ => new CodePane(window.Clipboard));
        handbook.PageChanged += async () => await view.PositionArticleAsync(window);
        handbook.PropertyChanged += async (_, change) =>
        {
            if (change.PropertyName == nameof(handbook.SettingsOpen))
            {
                await view.FocusSettingsAsync(window);
            }
        };
        application.DiagnosticReported += (_, diagnostic) =>
        {
            Trace.WriteLine(diagnostic);
            Console.Error.WriteLine(diagnostic);
            handbook.Problem = diagnostic.ToString();
        };

        application.Run();
    }
}