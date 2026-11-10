using System.Runtime.InteropServices;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class SettingsViewModel : ObservableObject
{
    private readonly IFormatter _format;
    private readonly ISnapshotLoop _loop;
    private readonly ISettingsStore _store;

    public SettingsViewModel(
        ILocalizer strings,
        IFormatter format,
        ISnapshotLoop loop,
        ISettingsStore store,
        AppSettings preferences)
    {
        _format = format;
        _loop = loop;
        _store = store;
        Strings = strings;
        Preferences = preferences;
        SetLanguage = new RelayCommand<string>(code => Preferences = Preferences with { Language = code! });
        SetTheme = new RelayCommand<string>(theme => Preferences = Preferences with { Theme = theme! });
        SetInterval = new RelayCommand<int>(interval => Preferences = Preferences with { Interval = interval });
        SetBitRates = new RelayCommand<bool>(bits => Preferences = Preferences with { BitRates = bits });
    }

    public ILocalizer Strings { get; }

    [ObservableProperty]
    public partial AppSettings Preferences { get; private set; }

    public string Host { get; } = Environment.MachineName;

    public string Platform { get; } = RuntimeInformation.OSDescription;

    public string Version { get; } = typeof(SettingsViewModel).Assembly.GetName().Version!.ToString(3);

    public IRelayCommand SetLanguage { get; }

    public IRelayCommand SetTheme { get; }

    public IRelayCommand SetInterval { get; }

    public IRelayCommand SetBitRates { get; }

    partial void OnPreferencesChanged(AppSettings oldValue, AppSettings newValue)
    {
        // The constructor sets the loaded settings, which are already applied.
        if (oldValue is null)
        {
            return;
        }

        if (newValue.Language != oldValue.Language)
        {
            Strings.Load(newValue.Language);
        }

        _loop.Interval = newValue.Interval;
        _format.BitRates = newValue.BitRates;
        _store.Save(newValue);
    }
}