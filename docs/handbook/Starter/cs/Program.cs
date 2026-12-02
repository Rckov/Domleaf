using Domleaf;
using Domleaf.Windowing;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Application app = new();
        app.OpenWindow(new WindowOptions
        {
            Page = "Views/MainView.html",
            Title = "First window",
            ClientSize = new(560, 360)
        });
        app.Run();
    }
}