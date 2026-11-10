using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Processes;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class HistoryViewModel : ObservableObject
{
    private readonly IUsageHistory _history;

    public HistoryViewModel(
        ILocalizer strings,
        ISnapshotLoop loop,
        IUsageHistory history)
    {
        _history = history;
        Strings = strings;
        Sort = new RelayCommand<string>(column => SortBy(column!));
        Clear = new RelayCommand(() =>
        {
            _history.Clear();
            Refresh();
        });
        Usage = [];
        Search = string.Empty;
        SortColumn = "Cpu";
        Descending = true;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    [ObservableProperty]
    public partial IReadOnlyList<ProcessUsage> Usage { get; private set; }

    [ObservableProperty]
    public partial string Search { get; set; }

    [ObservableProperty]
    public partial string SortColumn { get; private set; }

    [ObservableProperty]
    public partial bool Descending { get; private set; }

    public IRelayCommand Sort { get; }

    public IRelayCommand Clear { get; }

    partial void OnSearchChanged(string value) => Refresh();

    private void Update(Snapshot snapshot)
    {
        _history.Record(snapshot);
        Refresh();
    }

    private void Refresh()
    {
        List<ProcessUsage> usage = new(_history.Usage.Count);
        foreach (ProcessUsage entry in _history.Usage)
        {
            if (entry.Name.Contains(Search, StringComparison.OrdinalIgnoreCase))
            {
                usage.Add(entry);
            }
        }

        usage.Sort(Compare);
        Usage = usage;
    }

    private void SortBy(string column)
    {
        Descending = column == SortColumn ? !Descending : column != "Name";
        SortColumn = column;
        Refresh();
    }

    private int Compare(ProcessUsage left, ProcessUsage right)
    {
        int result = SortColumn switch
        {
            "Cpu" => left.Cpu.CompareTo(right.Cpu),
            "Read" => left.Read.CompareTo(right.Read),
            "Written" => left.Written.CompareTo(right.Written),
            _ => 0,
        };
        if (result == 0)
        {
            result = string.Compare(left.Name, right.Name, StringComparison.OrdinalIgnoreCase);
        }

        return Descending ? -result : result;
    }
}