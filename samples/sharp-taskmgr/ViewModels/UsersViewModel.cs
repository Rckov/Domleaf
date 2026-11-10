using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Sessions;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class UsersViewModel : ObservableObject
{
    private readonly ISessionService _sessions;

    public UsersViewModel(
        ILocalizer strings,
        ISnapshotLoop loop,
        ISessionService sessions)
    {
        _sessions = sessions;
        Strings = strings;
        Select = new RelayCommand<SessionReading>(session => Selected = session);
        Disconnect = new AsyncRelayCommand(() => RunAsync(_sessions.Disconnect), () => Selected is not null);
        SignOut = new RelayCommand(() => Confirming = true, () => Selected is not null);
        ConfirmSignOut = new AsyncRelayCommand(() => RunAsync(_sessions.Logoff), () => Selected is not null);
        Cancel = new RelayCommand(() => Confirming = false);
        DismissError = new RelayCommand(() => Error = string.Empty);
        Sessions = [];
        Error = string.Empty;
        loop.Updated += Update;
    }

    public ILocalizer Strings { get; }

    [ObservableProperty]
    public partial IReadOnlyList<SessionReading> Sessions { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(Disconnect))]
    [NotifyCanExecuteChangedFor(nameof(SignOut))]
    [NotifyCanExecuteChangedFor(nameof(ConfirmSignOut))]
    public partial SessionReading? Selected { get; private set; }

    [ObservableProperty]
    public partial bool Confirming { get; private set; }

    [ObservableProperty]
    public partial string Error { get; private set; }

    public IRelayCommand Select { get; }

    public IAsyncRelayCommand Disconnect { get; }

    public IRelayCommand SignOut { get; }

    public IAsyncRelayCommand ConfirmSignOut { get; }

    public IRelayCommand Cancel { get; }

    public IRelayCommand DismissError { get; }

    partial void OnSelectedChanged(SessionReading? oldValue, SessionReading? newValue)
    {
        if (oldValue?.Id != newValue?.Id)
        {
            Confirming = false;
        }
    }

    private void Update(Snapshot snapshot)
    {
        SessionReading? selected = null;
        foreach (SessionReading session in snapshot.Sessions)
        {
            if (session.Id == Selected?.Id)
            {
                selected = session;
            }
        }

        Sessions = snapshot.Sessions;
        Selected = selected;
    }

    private async Task RunAsync(Action<int> action)
    {
        int id = Selected!.Id;
        Confirming = false;
        try
        {
            await Task.Run(() => action(id));
            Error = string.Empty;
        }
        catch (Win32Exception exception)
        {
            Error = Strings.Describe(exception);
        }
    }
}