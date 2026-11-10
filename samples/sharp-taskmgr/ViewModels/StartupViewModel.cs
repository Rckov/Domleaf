using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Lavret.Binding.Models;
using Taskmgr.Abstractions;
using Taskmgr.Models.Startup;

namespace Taskmgr.ViewModels;

[GenerateAccessor]
internal partial class StartupViewModel : ObservableObject
{
    private readonly IStartupService _startup;
    private IReadOnlyList<StartupEntry> _all;

    public StartupViewModel(ILocalizer strings, IStartupService startup)
    {
        _startup = startup;
        _all = startup.Read();
        Strings = strings;
        Refresh = new RelayCommand(() =>
        {
            _all = _startup.Read();
            Filter();
        });
        OpenSettings = new RelayCommand(startup.OpenSettings);
        Entries = _all;
        Search = string.Empty;

        // The scope column is translated by a converter, so the rows are rebuilt for a new language.
        strings.PropertyChanged += (_, _) => Filter();
    }

    public ILocalizer Strings { get; }

    [ObservableProperty]
    public partial IReadOnlyList<StartupEntry> Entries { get; private set; }

    [ObservableProperty]
    public partial string Search { get; set; }

    public IRelayCommand Refresh { get; }

    public IRelayCommand OpenSettings { get; }

    partial void OnSearchChanged(string value) => Filter();

    private void Filter()
    {
        List<StartupEntry> entries = new(_all.Count);
        foreach (StartupEntry entry in _all)
        {
            if (entry.Name.Contains(Search, StringComparison.OrdinalIgnoreCase))
            {
                entries.Add(entry);
            }
        }

        Entries = entries;
    }
}