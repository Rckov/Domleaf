using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf;
using Taskmgr.Abstractions;
using Taskmgr.Models.Tests;

namespace Taskmgr.ViewModels;

[BindableModel]
internal partial class TestsViewModel : ObservableObject
{
    public TestsViewModel(ILocalizer strings)
    {
        Strings = strings;
        Colors = [new("Red"), new("Green"), new("Blue"), new("Amber"), new("Violet")];
        Color = Colors[0];
        Folders =
        [
            new("Documents",
            [
                new("Reports", [new("2025", []), new("2026", [])]),
                new("Notes", []),
            ]),
            new("Pictures", [new("Screenshots", [])]),
            new("Music", []),
        ];
        Size = "Medium";
        Mode = "Auto";
        Tab = "Text";
        Name = string.Empty;
        Log = string.Empty;
        Notify = true;
        Run = new RelayCommand<string>(action => Log = action ?? string.Empty);
        SetMode = new RelayCommand<string>(mode => Mode = mode ?? Mode);
        Choose = new RelayCommand<TestOption>(option => Color = option);
        Remove = new RelayCommand<TestOption>(RemoveColor, option => option is not null && Colors.Count > 1);
        Locked = new RelayCommand(() => { }, () => false);
    }

    public ILocalizer Strings { get; }

    public ObservableCollection<TestOption> Colors { get; }

    public IReadOnlyList<TestNode> Folders { get; }

    [ObservableProperty]
    public partial TestOption? Color { get; set; }

    [ObservableProperty]
    public partial TestNode? Folder { get; set; }

    [ObservableProperty]
    public partial string Size { get; set; }

    [ObservableProperty]
    public partial string Mode { get; private set; }

    [ObservableProperty]
    public partial string Tab { get; set; }

    [ObservableProperty]
    public partial string Name { get; set; }

    [ObservableProperty]
    public partial bool Notify { get; set; }

    [ObservableProperty]
    public partial bool Agree { get; set; }

    [ObservableProperty]
    public partial string Log { get; private set; }

    public IRelayCommand Run { get; }

    public IRelayCommand SetMode { get; }

    public IRelayCommand Choose { get; }

    public IRelayCommand Remove { get; }

    public IRelayCommand Locked { get; }

    private void RemoveColor(TestOption? option)
    {
        if (option is null || !Colors.Remove(option))
        {
            return;
        }

        if (Color == option)
        {
            Color = Colors[0];
        }

        Remove.NotifyCanExecuteChanged();
    }
}
