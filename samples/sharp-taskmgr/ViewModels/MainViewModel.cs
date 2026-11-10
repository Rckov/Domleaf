using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class MainViewModel : ObservableObject
{
    public MainViewModel(
        ILocalizer strings,
        ISnapshotLoop loop,
        SettingsViewModel settings,
        RunTaskViewModel runTask)
    {
        Strings = strings;
        Settings = settings;
        RunTask = runTask;
        Navigate = new RelayCommand<string>(page => Page = page!);
        Page = "Processes";
        loop.Updated += snapshot => ProcessCount = snapshot.Processes.Count;
    }

    public ILocalizer Strings { get; }

    public SettingsViewModel Settings { get; }

    public RunTaskViewModel RunTask { get; }

    [ObservableProperty]
    public partial string Page { get; private set; }

    [ObservableProperty]
    public partial int? ProcessCount { get; private set; }

    public IRelayCommand Navigate { get; }
}