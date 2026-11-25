using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class SettingsViewModel : ObservableObject
{
    private readonly SettingsFile _file;
    private HandbookSettings _settings;
    private string? _problemKey;

    internal SettingsViewModel(SettingsFile file)
    {
        _file = file;
        try
        {
            _settings = file.Load();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            _settings = new HandbookSettings();
            _problemKey = "ReadFailed";
        }

        Ui = new UiText(_settings.Language);
    }

    public UiText Ui { get; private set; }
    public string SaveProblem => _problemKey is { } key ? Ui[key] : "";

    public string Language
    {
        get => _settings.Language;
        set
        {
            if (value == Language)
            {
                return;
            }

            if (!HandbookSettings.SupportsLanguage(value))
            {
                throw new ArgumentOutOfRangeException(nameof(value));
            }

            _settings = _settings with { Language = value };
            Ui = new UiText(value);
            Save();
            OnPropertyChanged();
            OnPropertyChanged(nameof(Ui));
        }
    }

    public string Theme
    {
        get => _settings.Theme;
        set
        {
            if (value == Theme)
            {
                return;
            }

            if (!HandbookSettings.SupportsTheme(value))
            {
                throw new ArgumentOutOfRangeException(nameof(value));
            }

            _settings = _settings with { Theme = value };
            Save();
            OnPropertyChanged();
        }
    }

    private void Save()
    {
        try
        {
            _file.Save(_settings);
            _problemKey = null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            _problemKey = "SaveFailed";
        }

        OnPropertyChanged(nameof(SaveProblem));
    }
}