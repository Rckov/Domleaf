using System.Diagnostics;

namespace Domleaf.Handbook;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new();
        SettingsViewModel settings = new(new SettingsFile(Path.Combine(AppContext.BaseDirectory, "settings.json")));
        TopicCatalog catalog = new(application, settings);
        HandbookViewModel handbook = new(catalog, settings);
        Window window = new("Views/Handbook.html")
        {
            Title = "Domleaf",
            Chrome = WindowChrome.Custom,
            Width = 1176,
            Height = 820,
            MinWidth = 720,
            MinHeight = 480,
            DataContext = handbook
        };
        RegisterComponents(application, catalog, handbook, window);

        application.ProblemReported += (_, message) =>
        {
            Trace.WriteLine(message);
            Console.Error.WriteLine(message);
            handbook.ReportProblem(message);
        };
        handbook.PageChanged += () => window.UpdateDom(document => document.QuerySelector("#reading")?.ScrollTo(0, 0));

        application.Show(window);
        application.Run();
    }

    private static void RegisterComponents(Application application, TopicCatalog catalog, HandbookViewModel handbook, Window window)
    {
        foreach (Topic topic in catalog.Topics)
        {
            if (topic.CreateModel is not { } create)
            {
                continue;
            }

            object model = create();
            application.AddComponent(topic.Tag, _ => model);
            DemoCaptions.Register(application, topic.Key, handbook.Preferences);
        }

        application.AddComponent("example-preview", _ => new ExamplePreview());
        application.AddComponent("source-workspace", _ => handbook.Sources);
        application.AddComponent("code-pane", _ => new CodePaneViewModel());
        FileManagerView fileManager = new(handbook.Files);
        application.AddComponent("file-manager", _ => fileManager);
        handbook.Files.FocusRequested += () => window.UpdateDom(fileManager.Focus);
    }
}