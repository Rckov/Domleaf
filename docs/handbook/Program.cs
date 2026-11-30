using Domleaf.Windowing;
using Domleaf.Dom;
using System.Diagnostics;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Services;
using Domleaf.Handbook.ViewModels;
using Domleaf.Handbook.Views;

namespace Domleaf.Handbook;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new();
        SettingsService settingsService = new(Path.Combine(AppContext.BaseDirectory, "settings.json"));
        SettingsViewModel settings = new(settingsService);
        TopicCatalog catalog = new(settings.Ui);
        SourceWorkspaceViewModel sources = new(settings, new TopicSourceService());
        HandbookViewModel handbook = new(catalog, settings, sources);

        var view = new HandbookView(handbook, application.Preferences.Current);
        application.Preferences.Changed += view.ApplyAppearance;
        Window window = application.OpenWindow(new WindowOptions
        {
            Page = "Views/Handbook.html",
            Title = "Domleaf",
            Chrome = WindowChrome.Custom,
            ClientSize = new(1176, 820),
            MinClientSize = new(720, 480),
            DataContext = view
        });

        RegisterExamples(application, catalog, settings);
        application.AddComponent("example-preview", _ => new ExamplePreview());
        application.AddComponent("source-workspace", _ => sources);
        application.AddComponent("code-pane", _ => new CodePane(window.Clipboard));

        handbook.PageChanged += async () =>
        {
            try
            {
                await window.UpdateDomAsync(document => document.QuerySelector("#reading")?.ScrollTo(0, 0));
            }
            catch (DomleafOperationCanceledException error) when (error.Reason is CancellationReason.OwnerClosed or CancellationReason.ApplicationStopping) { }
        };
        application.DiagnosticReported += (_, message) =>
        {
            Trace.WriteLine(message);
            Console.Error.WriteLine(message);
            handbook.Problem = message.ToString();
        };

        application.Run();
    }

    private static void RegisterExamples(Application application, TopicCatalog catalog, SettingsViewModel settings)
    {
        Register("Palette", new PaletteModel());
        Register("Moire", new MoireModel());
        Register("Tree", new TreeModel());
        Register("Input", new InputModel());
        Register("Condition", new ConditionModel());
        Register("Selection", new SelectionModel());
        Register("Command", new CommandModel());
        Register("Tabs", new TabsModel());
        Register("Focus", new FocusModel());
        Register("Dispatch", new DispatchModel(application));

        void Register(string key, object model)
        {
            application.AddComponent(catalog[key].Tag, _ => model);
            application.AddConverter(DemoCaptions.ConverterName(key), value =>
                DemoCaptions.TranslateCaption(key, value, settings.Language));
        }
    }
}
