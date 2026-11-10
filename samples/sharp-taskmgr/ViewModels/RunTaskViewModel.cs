using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class RunTaskViewModel : ObservableObject
{
    private readonly IProcessService _processes;

    public RunTaskViewModel(IProcessService processes)
    {
        _processes = processes;
        Open = new RelayCommand(() => IsOpen = true);
        Cancel = new RelayCommand(() => IsOpen = false);
        Run = new AsyncRelayCommand(StartAsync, () => Target.Trim().Length > 0);
        Target = string.Empty;
        Error = string.Empty;
    }

    [ObservableProperty]
    public partial bool IsOpen { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(Run))]
    public partial string Target { get; set; }

    [ObservableProperty]
    public partial bool Elevated { get; set; }

    [ObservableProperty]
    public partial string Error { get; private set; }

    public IRelayCommand Open { get; }

    public IRelayCommand Cancel { get; }

    public IAsyncRelayCommand Run { get; }

    private async Task StartAsync()
    {
        string target = Target.Trim();
        bool elevated = Elevated;
        try
        {
            // An elevated start waits for the UAC prompt, so it runs off the UI thread.
            await Task.Run(() => _processes.Start(target, elevated));
            Error = string.Empty;
            IsOpen = false;
        }
        catch (Win32Exception exception)
        {
            Error = exception.Message;
        }
    }
}