using Lavret.Binding;
using Lavret.Components;
using Lavret.Diagnostics;
using Lavret.Hosting;
using Lavret.Platforms.Windows;
using Lavret.Windowing;
using Microsoft.Extensions.DependencyInjection;
using Taskmgr.Abstractions;
using Taskmgr.Localization;
using Taskmgr.Services;
using Taskmgr.ViewModels;
using Taskmgr.Views.Converters;

View? view = null;

ServiceCollection services = new();
services.AddSingleton<ISettingsStore, SettingsStore>();
services.AddSingleton(container => container.GetRequiredService<ISettingsStore>().Load());
services.AddSingleton<ILocalizer, Localizer>();
services.AddSingleton<IFormatter, Formatter>();
services.AddSingleton<ISessionService, SessionService>();
services.AddSingleton<IProcessService, ProcessService>();
services.AddSingleton<IServiceController, ServiceController>();
services.AddSingleton<IProcessSampler, ProcessSampler>();
services.AddSingleton<IStartupService, StartupService>();
services.AddSingleton<ISystemSampler, SystemSampler>();
services.AddSingleton<IUsageHistory, UsageHistory>();
services.AddSingleton<IPngWriter, PngWriter>();
services.AddSingleton(new TaskmgrResources(typeof(MainViewModel).Assembly));
services.AddSingleton<IProcessIcons, ProcessIcons>();
services.AddSingleton<Func<IUiDispatcher?>>(() => view?.Dispatcher);
services.AddSingleton<ISnapshotLoop, SnapshotLoop>();
services.AddSingleton<ViewConverters>();
services.AddSingleton<RunTaskViewModel>();
services.AddSingleton<ProcessesViewModel>();
services.AddSingleton<PerformanceViewModel>();
services.AddSingleton<HistoryViewModel>();
services.AddSingleton<StartupViewModel>();
services.AddSingleton<UsersViewModel>();
services.AddSingleton<ServicesViewModel>();
services.AddSingleton<SettingsViewModel>();
services.AddSingleton<MainViewModel>();

using ServiceProvider provider = services.BuildServiceProvider();
ComponentLibrary components = new ComponentLibrary()
    .SetModel("taskmgr-processes", _ => provider.GetRequiredService<ProcessesViewModel>())
    .SetModel("taskmgr-performance", _ => provider.GetRequiredService<PerformanceViewModel>())
    .SetModel("taskmgr-history", _ => provider.GetRequiredService<HistoryViewModel>())
    .SetModel("taskmgr-startup", _ => provider.GetRequiredService<StartupViewModel>())
    .SetModel("taskmgr-users", _ => provider.GetRequiredService<UsersViewModel>())
    .SetModel("taskmgr-services", _ => provider.GetRequiredService<ServicesViewModel>())
    .SetModel("taskmgr-settings", _ => provider.GetRequiredService<SettingsViewModel>());

view = View.FromEmbedded(typeof(MainViewModel).Assembly, "Views/MainView.html", new ViewOptions
{
    DataContext = provider.GetRequiredService<MainViewModel>(),
    Components = components,
    Converters = provider.GetRequiredService<ViewConverters>().Create(),
    Resources = provider.GetRequiredService<TaskmgrResources>(),
});

foreach (Diagnostic diagnostic in view.Diagnostics)
{
    Console.Error.WriteLine(diagnostic);
}

WindowOptions options = new()
{
    Title = "Taskmgr",
    Width = 1280,
    Height = 800,
    MinWidth = 1040,
    MinHeight = 640,
    Chrome = WindowChrome.Custom,
    IconPath = Path.Combine(AppContext.BaseDirectory, "Taskmgr.ico"),
};

provider.GetRequiredService<ISnapshotLoop>().Start();
return new WindowsHost(view, options).Run();