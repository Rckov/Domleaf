using Domleaf;

namespace StarterApp._1;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application application = new(new EmbeddedResourceProvider(typeof(Program).Assembly));
        application.Show(new Window("Views/MainView.html")
        {
            DataContext = new MainViewModel(application.Dispatcher),
            Title = "StarterApp.1",
            Width = 720,
            Height = 480,
            IconPath = Path.Combine(AppContext.BaseDirectory, "DomleafApp.ico"),
        });
        application.Run();
    }
}