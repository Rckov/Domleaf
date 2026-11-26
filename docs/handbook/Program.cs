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
        FileManagerViewModel files = new(settings, new FileManagerService());
        HandbookViewModel handbook = new(catalog, settings, sources);

        Window window = new("Views/Handbook.html")
        {
            Title = "Domleaf",
            Chrome = WindowChrome.Custom,
            Width = 1176,
            Height = 820,
            MinWidth = 720,
            MinHeight = 480,
            DataContext = new HandbookView(handbook)
        };

        RegisterExamples(application, catalog, settings);
        ClipboardService clipboard = new();
        FileManagerView fileManager = new(files);
        application.AddComponent("example-preview", _ => new ExamplePreview());
        application.AddComponent("source-workspace", _ => sources);
        application.AddComponent("code-pane", _ => new CodePane(clipboard));
        application.AddComponent("file-manager", _ => fileManager);
        application.AddComponent("file-tool", _ => new FileTool());

        files.FocusRequested += () => window.UpdateDom(fileManager.Focus);
        handbook.PageChanged += () => window.UpdateDom(document => document.QuerySelector("#reading")?.ScrollTo(0, 0));
        application.ProblemReported += (_, message) =>
        {
            Trace.WriteLine(message);
            Console.Error.WriteLine(message);
            handbook.ReportProblem(message);
        };

        application.Show(window);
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