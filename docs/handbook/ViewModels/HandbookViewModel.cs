using System.ComponentModel;
using System.Windows.Input;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed partial class HandbookViewModel : ObservableObject
{
    private readonly TopicCatalog _catalog;
    private Topic? _article;
    private bool _returnToIndex;
    private string _query = "";

    internal HandbookViewModel(TopicCatalog catalog, SettingsViewModel preferences)
    {
        _catalog = catalog;
        Preferences = preferences;
        Sources = new SourceWorkspaceViewModel(preferences);
        Guide = new ArticleGuide(preferences, Sources);
        Results = catalog.Topics;
        GallerySection = catalog.GalleryGroups[0].Key;

        OpenTopicCommand = new RelayCommand<Topic>(OpenTopic);
        OpenPaletteCommand = new RelayCommand(() => OpenTopic(catalog["Palette"]));
        ShowGalleryCommand = new RelayCommand(() => ShowCatalog(index: false));
        ShowIndexCommand = new RelayCommand(() => ShowCatalog(index: true));
        ShowSettingsCommand = new RelayCommand(ShowSettings);
        BackCommand = new RelayCommand(GoBack);
        Preferences.PropertyChanged += OnPreferencesChanged;
    }

    internal event Action? PageChanged;
    internal SourceWorkspaceViewModel Sources { get; }

    public SettingsViewModel Preferences { get; }
    public ArticleGuide Guide { get; }
    public Topic Moire => _catalog["Moire"];
    public TopicGroup[] Groups => _catalog.Groups;
    public TopicGroup[] GalleryGroups => _catalog.GalleryGroups;
    public Topic[] Results { get; private set; }
    public string Language => Preferences.Language;

    [ObservableProperty]
    public partial string GallerySection { get; set; }

    public bool IsSettingsOpen { get; private set; }
    public Topic? CurrentTopic => IsSettingsOpen ? null : _article;
    public bool IsSearching => !IsSettingsOpen && _article is null && HasQuery;
    public bool NoResults => Results.Length == 0;
    public bool IsIndex => AtCatalog && _returnToIndex;
    public bool IsGallery => AtCatalog && !_returnToIndex;
    private bool AtCatalog => !IsSettingsOpen && _article is null && !HasQuery;
    private bool HasQuery => !string.IsNullOrWhiteSpace(Query);

    public string BackLabel => Preferences.Ui[IsSettingsOpen && _article is not null ? "BackToArticle" :
        HasQuery ? "BackToResults" : _returnToIndex ? "BackToIndex" : "BackToGallery"];

    public string Query
    {
        get => _query;
        set
        {
            if (_query == value)
            {
                return;
            }

            _query = value;
            Results = _catalog.Search(value);
            _article = null;
            IsSettingsOpen = false;
            NotifyPageChanged();
        }
    }

    public string Problem { get; private set => SetProperty(ref field, value); } = "";

    public IRelayCommand<Topic> OpenTopicCommand { get; }
    public IRelayCommand OpenPaletteCommand { get; }
    public IRelayCommand ShowGalleryCommand { get; }
    public IRelayCommand ShowIndexCommand { get; }
    public IRelayCommand ShowSettingsCommand { get; }
    public IRelayCommand BackCommand { get; }
    public Action<DomEvent> ActivateButton => OnButtonKeyDown;
    public Action<DomEvent> ActivateWindowButton => WindowKeys.Activate;

    internal void ReportProblem(string message) => Problem = message;

    private void OnButtonKeyDown(DomEvent e)
    {
        if (!Keyboard.Activate(e))
        {
            return;
        }

        switch (e.Parameter)
        {
            case Topic topic:
                OpenTopic(topic);
                break;
            case ICommand command when command.CanExecute(null):
                command.Execute(null);
                break;
        }
    }

    private void OpenTopic(Topic? topic)
    {
        if (topic is null)
        {
            return;
        }

        Sources.Open(topic);
        Guide.Open(topic);
        _article = topic;
        IsSettingsOpen = false;
        NotifyPageChanged();
    }

    private void ShowCatalog(bool index)
    {
        _returnToIndex = index;
        _query = "";
        Results = _catalog.Topics;
        _article = null;
        IsSettingsOpen = false;
        NotifyPageChanged();
    }

    private void ShowSettings()
    {
        if (IsSettingsOpen)
        {
            return;
        }

        IsSettingsOpen = true;
        NotifyPageChanged();
    }

    private void GoBack()
    {
        if (IsSettingsOpen)
        {
            IsSettingsOpen = false;
        }
        else
        {
            _article = null;
        }

        NotifyPageChanged();
    }

    private void OnPreferencesChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(SettingsViewModel.Language))
        {
            return;
        }

        _catalog.RefreshLanguage();
        Sources.RefreshLanguage();
        OnPropertyChanged(nameof(Language));
        OnPropertyChanged(nameof(BackLabel));
    }

    private void NotifyPageChanged()
    {
        OnPropertyChanged(string.Empty);
        PageChanged?.Invoke();
    }
}