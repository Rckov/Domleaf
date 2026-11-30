using Domleaf.Windowing;
using Domleaf.Threading;
using System.Diagnostics;
using Domleaf;

namespace StarterApp._1;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new();
        MainViewModel model = new(application.Dispatcher);
        application.DiagnosticReported += (_, diagnostic) =>
        {
            Trace.WriteLine(diagnostic);
            model.Report(diagnostic.ToString());
        };
        application.AddComponent("folder-results", _ => model);
        var window = application.OpenWindow(new WindowOptions
        {
            Page = "Views/MainView.html",
            DataContext = model,
            Title = "StarterApp.1",
            ClientSize = new(720, 480),
            IconPath = Path.Combine(AppContext.BaseDirectory, "DomleafApp.ico"),
        });
        model.Attach(application, window);
        application.Run();
    }
}