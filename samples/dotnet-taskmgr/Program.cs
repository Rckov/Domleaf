using Domleaf;
using Microsoft.Extensions.DependencyInjection;
using Taskmgr.Abstractions;
using Taskmgr.Localization;
using Taskmgr.Services;
using Taskmgr.ViewModels;
using Taskmgr.Views.Converters;

namespace Taskmgr;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        TaskmgrResources resources = new(typeof(MainViewModel).Assembly);
        using Application application = new(resources);
        application.ProblemReported += (_, problem) => Console.Error.WriteLine(problem);

        ServiceCollection services = new();
        services.AddSingleton(application.Dispatcher);
        services.AddSingleton(resources);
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
        services.AddSingleton<IProcessIcons, ProcessIcons>();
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
        services.AddSingleton<TestsViewModel>();
        services.AddSingleton<MainViewModel>();

        using ServiceProvider provider = services.BuildServiceProvider();
        provider.GetRequiredService<ViewConverters>().Register(application);
        application.AddComponent("taskmgr-processes", _ => provider.GetRequiredService<ProcessesViewModel>());
        application.AddComponent("taskmgr-performance", _ => provider.GetRequiredService<PerformanceViewModel>());
        application.AddComponent("taskmgr-history", _ => provider.GetRequiredService<HistoryViewModel>());
        application.AddComponent("taskmgr-startup", _ => provider.GetRequiredService<StartupViewModel>());
        application.AddComponent("taskmgr-users", _ => provider.GetRequiredService<UsersViewModel>());
        application.AddComponent("taskmgr-services", _ => provider.GetRequiredService<ServicesViewModel>());
        application.AddComponent("taskmgr-settings", _ => provider.GetRequiredService<SettingsViewModel>());
        application.AddComponent("taskmgr-tests", _ => provider.GetRequiredService<TestsViewModel>());

        application.Show(new Window("Views/MainView.html")
        {
            DataContext = provider.GetRequiredService<MainViewModel>(),
            Title = "Taskmgr",
            Width = 1280,
            Height = 800,
            MinWidth = 1040,
            MinHeight = 640,
            Chrome = WindowChrome.Custom,
            IconPath = Path.Combine(AppContext.BaseDirectory, "Taskmgr.ico"),
        });

        provider.GetRequiredService<ISnapshotLoop>().Start();
        application.Run();
    }
}