using Lavret.Hosting;
using Lavret.Windowing;

namespace Lavret.Platforms.Windows;

public sealed class WindowsHost(View view, WindowOptions? options = null)
{
    private readonly WindowOptions _options = options ?? new WindowOptions();

    public int Run()
    {
        WindowsApplication application = new();
        return application.Run(view, _options);
    }
}