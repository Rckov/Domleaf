using System.Diagnostics;

namespace Domleaf.Handbook;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        var preferences = new HandbookPreferences();
        using var app = new Application(new HandbookViewResources());
        var book = new HandbookModel(app, preferences);
        app.ProblemReported += (_, message) =>
        {
            Trace.WriteLine(message);
            Console.Error.WriteLine(message);
            book.ReportProblem(message);
        };
        foreach (Topic topic in book.Topics)
        {
            if (topic.CreateModel is not { } create) continue;
            object model = create();
            foreach (string language in HandbookLocalization.Languages)
                app.AddComponent(HandbookLocalization.Tag(topic.Tag, language), _ => model);
        }
        app.AddComponent("source-workspace", _ => book.Sources);
        app.AddComponent("code-pane", _ => new CodePresenter());
        var window = new Window("Views/Handbook.html")
        {
            Title = "Domleaf",
            Chrome = WindowChrome.Custom,
            Width = 1176, Height = 820, MinWidth = 720, MinHeight = 480,
            DataContext = book
        };
        book.PageChanged += () => window.UpdateDom(doc =>
        {
            doc.QuerySelector("#reading")?.ScrollTo(0, 0);
        });
        app.Show(window);
        app.Run();
    }
}
