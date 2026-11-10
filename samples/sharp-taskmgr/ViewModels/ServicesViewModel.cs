using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Services;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class ServicesViewModel : ObservableObject
{
    private readonly IServiceController _services;

    public ServicesViewModel(
        ILocalizer strings,
        ISnapshotLoop loop,
        IServiceController services)
    {
        _services = services;
        Strings = strings;
        Select = new RelayCommand<ServiceReading>(service => Selected = service);
        Sort = new RelayCommand<string>(column => SortBy(column!));
        Start = new AsyncRelayCommand(() => RunAsync(_services.Start), () => Selected?.State == ServiceState.Stopped);
        Stop = new AsyncRelayCommand(() => RunAsync(_services.Stop), () => Selected?.State == ServiceState.Running);
        Restart = new AsyncRelayCommand(() => RunAsync(_services.Restart), () => Selected?.State == ServiceState.Running);
        DismissError = new RelayCommand(() => Error = string.Empty);
        Services = [];
        Search = string.Empty;
        SortColumn = "Name";
        Error = string.Empty;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    [ObservableProperty]
    public partial Snapshot? Latest { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<ServiceReading> Services { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(Start))]
    [NotifyCanExecuteChangedFor(nameof(Stop))]
    [NotifyCanExecuteChangedFor(nameof(Restart))]
    public partial ServiceReading? Selected { get; private set; }

    [ObservableProperty]
    public partial string Search { get; set; }

    [ObservableProperty]
    public partial string SortColumn { get; private set; }

    [ObservableProperty]
    public partial bool Descending { get; private set; }

    [ObservableProperty]
    public partial string Error { get; private set; }

    public IRelayCommand Select { get; }

    public IRelayCommand Sort { get; }

    public IAsyncRelayCommand Start { get; }

    public IAsyncRelayCommand Stop { get; }

    public IAsyncRelayCommand Restart { get; }

    public IRelayCommand DismissError { get; }

    partial void OnSearchChanged(string value) => Refresh();

    private void Update(Snapshot snapshot)
    {
        Latest = snapshot;
        Refresh();
    }

    private void Refresh()
    {
        if (Latest is null)
        {
            return;
        }

        List<ServiceReading> services = new(Latest.Services.Count);
        foreach (ServiceReading service in Latest.Services)
        {
            if (service.DisplayName.Contains(Search, StringComparison.OrdinalIgnoreCase))
            {
                services.Add(service);
            }
        }

        services.Sort(Compare);
        Services = services;
        Selected = services.Find(service => service.Name == Selected?.Name);
    }

    private void SortBy(string column)
    {
        Descending = column == SortColumn && !Descending;
        SortColumn = column;
        Refresh();
    }

    private int Compare(ServiceReading left, ServiceReading right)
    {
        int result = SortColumn switch
        {
            "Pid" => left.Pid.CompareTo(right.Pid),
            "State" => left.State.CompareTo(right.State),
            _ => 0,
        };
        if (result == 0)
        {
            result = string.Compare(left.DisplayName, right.DisplayName, StringComparison.OrdinalIgnoreCase);
        }

        return Descending ? -result : result;
    }

    private async Task RunAsync(Action<string> action)
    {
        string name = Selected!.Name;
        try
        {
            await Task.Run(() => action(name));
            Error = string.Empty;
        }
        catch (Exception exception) when (exception is Win32Exception or TimeoutException)
        {
            Error = Strings.Describe(exception);
        }
    }
}