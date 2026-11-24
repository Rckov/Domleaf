using System.Diagnostics;

namespace Domleaf.Handbook;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using var application = new Application(new HandbookViewResources());
        var settings = new SettingsViewModel(new SettingsFile(Path.Combine(AppContext.BaseDirectory, "settings.json")));
        var catalog = new TopicCatalog(application, settings);
        var handbook = new HandbookViewModel(catalog, settings);
        RegisterComponents(application, catalog, handbook);

        var window = new Window("Views/Handbook.html")
        {
            Title = "Domleaf",
            Chrome = WindowChrome.Custom,
            Width = 1176,
            Height = 820,
            MinWidth = 720,
            MinHeight = 480,
            DataContext = handbook
        };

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

    private static void RegisterComponents(Application application, TopicCatalog catalog, HandbookViewModel handbook)
    {
        foreach (Topic topic in catalog.Topics)
        {
            if (topic.Definition.CreateModel is not { } create) continue;

            object model = create();
            foreach (string language in HandbookLocalization.Languages)
                application.AddComponent(HandbookLocalization.Tag(topic.Tag, language), _ => model);
        }

        application.AddComponent("example-preview", _ => new ExamplePreview());
        application.AddComponent("source-workspace", _ => handbook.Sources);
        application.AddComponent("code-pane", _ => new CodePaneViewModel());
    }
}