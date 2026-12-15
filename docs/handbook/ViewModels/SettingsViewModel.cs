using System.Diagnostics.CodeAnalysis;
using System.Runtime.CompilerServices;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Binding;
using Domleaf.Handbook.Localization;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal class SettingsViewModel : ObservableObject
{
    private readonly SettingsService _settingsService;
    private HandbookSettings _settings;

    internal SettingsViewModel(SettingsService settingsService)
    {
        _settingsService = settingsService;
        if (!settingsService.TryLoad(out _settings))
        {
            SaveProblem = "ReadFailed";
        }

        Ui = new UiText(_settings.Language);
    }

    public UiText Ui
    {
        get; private set;
    }

    public bool ReducedMotion
    {
        get;
        internal set => SetProperty(ref field, value);
    }

    [AllowNull]
    public string SaveProblem
    {
        get => field is { } key ? Ui[key] : ""; private set;
    }

    public string Language
    {
        get => _settings.Language;
        set
        {
            if (value == Language)
            {
                return;
            }

            Ui = new UiText(value);
            Save(_settings with
            {
                Language = value
            });
            OnPropertyChanged(nameof(Ui));
        }
    }

    public string Theme
    {
        get => _settings.Theme;
        set
        {
            if (!HandbookSettings.SupportsTheme(value))
            {
                throw new ArgumentOutOfRangeException(nameof(value));
            }

            if (value != Theme)
            {
                Save(_settings with
                {
                    Theme = value
                });
            }
        }
    }

    private void Save(HandbookSettings settings, [CallerMemberName] string? property = null)
    {
        _settings = settings;
        SaveProblem = _settingsService.TrySave(settings) ? null : "SaveFailed";
        OnPropertyChanged(property);
        OnPropertyChanged(nameof(SaveProblem));
    }
}