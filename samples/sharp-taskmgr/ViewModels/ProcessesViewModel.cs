using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Processes;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class ProcessesViewModel : ObservableObject
{
    private readonly IProcessService _processes;

    public ProcessesViewModel(
        ILocalizer strings,
        ISnapshotLoop loop,
        IProcessService processes,
        RunTaskViewModel runTask)
    {
        _processes = processes;
        Strings = strings;
        RunTask = runTask;
        Select = new RelayCommand<ProcessReading>(process => Selected = process);
        Sort = new RelayCommand<string>(column => SortBy(column!));
        End = new AsyncRelayCommand(EndAsync, () => Selected is not null);
        DismissError = new RelayCommand(() => Error = string.Empty);
        ToggleUser = new RelayCommand(() => UserExpanded = !UserExpanded);
        ToggleSystem = new RelayCommand(() => SystemExpanded = !SystemExpanded);
        UserProcesses = [];
        SystemProcesses = [];
        UserExpanded = true;
        SystemExpanded = true;
        Search = string.Empty;
        SortColumn = "Cpu";
        Descending = true;
        Error = string.Empty;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    public RunTaskViewModel RunTask { get; }

    [ObservableProperty]
    public partial Snapshot? Latest { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<ProcessReading> UserProcesses { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<ProcessReading> SystemProcesses { get; private set; }

    [ObservableProperty]
    public partial bool UserExpanded { get; private set; }

    [ObservableProperty]
    public partial bool SystemExpanded { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(End))]
    public partial ProcessReading? Selected { get; private set; }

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

    public IAsyncRelayCommand End { get; }

    public IRelayCommand DismissError { get; }

    public IRelayCommand ToggleUser { get; }

    public IRelayCommand ToggleSystem { get; }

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

        List<ProcessReading> user = [];
        List<ProcessReading> system = [];
        foreach (ProcessReading process in Latest.Processes)
        {
            if (process.Name.Contains(Search, StringComparison.OrdinalIgnoreCase))
            {
                (process.IsSystem ? system : user).Add(process);
            }
        }

        user.Sort(Compare);
        system.Sort(Compare);
        UserProcesses = user;
        SystemProcesses = system;
        Selected = user.Find(process => process.Id == Selected?.Id) ?? system.Find(process => process.Id == Selected?.Id);
    }

    private void SortBy(string column)
    {
        Descending = column == SortColumn ? !Descending : column is not ("Name" or "User");
        SortColumn = column;
        Refresh();
    }

    private int Compare(ProcessReading left, ProcessReading right)
    {
        int result = SortColumn switch
        {
            "Pid" => left.Id.Pid.CompareTo(right.Id.Pid),
            "Status" => left.Hung.CompareTo(right.Hung),
            "User" => string.Compare(left.Owner?.User, right.Owner?.User, StringComparison.OrdinalIgnoreCase),
            "Threads" => Nullable.Compare(left.Threads, right.Threads),
            "Cpu" => Nullable.Compare(left.Cpu, right.Cpu),
            "Memory" => Nullable.Compare(left.WorkingSet, right.WorkingSet),
            "Disk" => Nullable.Compare(left.IoRate, right.IoRate),
            _ => 0,
        };
        if (result == 0)
        {
            result = string.Compare(left.Name, right.Name, StringComparison.OrdinalIgnoreCase);
        }

        return Descending ? -result : result;
    }

    private async Task EndAsync()
    {
        ProcessId id = Selected!.Id;
        try
        {
            await Task.Run(() => _processes.End(id));
            Error = string.Empty;
        }
        catch (Exception exception) when (exception is Win32Exception or UnauthorizedAccessException or InvalidOperationException)
        {
            Error = Strings.Describe(exception);
        }
    }
}