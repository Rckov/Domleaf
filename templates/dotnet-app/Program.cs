using System.Diagnostics;
using Domleaf;
using Domleaf.Windowing;

namespace StarterApp._1;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new();
        application.DiagnosticReported += (_, diagnostic) => Trace.WriteLine(diagnostic);
        MainViewModel model = new();
        application.OpenWindow(new WindowOptions
        {
            Page = "Views/MainView.html",
            DataContext = model,
            Title = "StarterApp.1",
            ClientSize = new(400, 260),
            IconPath = Path.Combine(AppContext.BaseDirectory, "DomleafApp.ico"),
        });
        application.Run();
    }
}