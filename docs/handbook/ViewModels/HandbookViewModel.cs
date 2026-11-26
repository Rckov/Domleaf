using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal partial class HandbookViewModel : ObservableObject
{
    private readonly TopicCatalog _catalog;
    private bool _settingsOpen;
    private string _catalogPage = "gallery";
    private string _query = "";

    internal HandbookViewModel(TopicCatalog catalog, SettingsViewModel settings, SourceWorkspaceViewModel sources)
    {
        _catalog = catalog;
        Settings = settings;
        Sources = sources;
        Results = catalog.Topics;
        GallerySection = catalog.GalleryGroups[0].Key;

        Settings.PropertyChanged += OnSettingsChanged;
    }

    internal event Action? PageChanged;

    public SourceWorkspaceViewModel Sources { get; }
    internal SettingsViewModel Settings { get; }
    public Topic Palette => _catalog["Palette"];
    public Topic Moire => _catalog["Moire"];
    public TopicGroup[] Groups => _catalog.Groups;
    public TopicGroup[] GalleryGroups => _catalog.GalleryGroups;
    public Topic[] Results { get; private set; }

    [ObservableProperty]
    public partial string GallerySection { get; set; }

    [ObservableProperty]
    public partial string ArticleSection { get; set; } = "example";

    public Topic? CurrentTopic { get; private set; }

    public string Page
    {
        get
        {
            if (_settingsOpen)
            {
                return "settings";
            }

            return CurrentTopic is null ? ReturnPage : "article";
        }
    }

    private string ReturnPage => string.IsNullOrWhiteSpace(Query) ? _catalogPage : "search";

    public string BackLabel => ReturnPage switch
    {
        "search" => Settings.Ui["BackToResults"],
        "index" => Settings.Ui["BackToIndex"],
        _ => Settings.Ui["BackToGallery"]
    };

    public string Query
    {
        get => _query;
        set
        {
            if (_query != value)
            {
                ShowCatalog(_catalogPage, value);
            }
        }
    }

    public string Problem { get; private set => SetProperty(ref field, value); } = "";

    public IRelayCommand<Topic> OpenTopicCommand => field ??= new RelayCommand<Topic>(OpenTopic);
    public IRelayCommand ShowGalleryCommand => field ??= new RelayCommand(() => ShowCatalog("gallery"));
    public IRelayCommand ShowIndexCommand => field ??= new RelayCommand(() => ShowCatalog("index"));
    public IRelayCommand ShowSettingsCommand => field ??= new RelayCommand(ShowSettings);
    public IRelayCommand BackCommand => field ??= new RelayCommand(GoBack);

    internal void ReportProblem(string message) => Problem = message;

    private void OpenTopic(Topic? topic)
    {
        if (topic is null)
        {
            return;
        }

        ArticleSection = "example";
        Sources.Open(topic);
        CurrentTopic = topic;
        _settingsOpen = false;
        NotifyPageChanged();
    }

    private void ShowCatalog(string page, string query = "")
    {
        _catalogPage = page;
        _query = query;
        Results = _catalog.Search(query);
        CurrentTopic = null;
        _settingsOpen = false;
        NotifyPageChanged();
    }

    private void ShowSettings()
    {
        if (_settingsOpen)
        {
            return;
        }

        _settingsOpen = true;
        NotifyPageChanged();
    }

    private void GoBack()
    {
        if (_settingsOpen)
        {
            _settingsOpen = false;
        }
        else
        {
            CurrentTopic = null;
        }

        NotifyPageChanged();
    }

    private void OnSettingsChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(SettingsViewModel.Language))
        {
            return;
        }

        _catalog.RefreshLanguage(Settings.Ui);
        Sources.RefreshLanguage();
        OnPropertyChanged(nameof(BackLabel));
    }

    private void NotifyPageChanged()
    {
        OnPropertyChanged(string.Empty);
        PageChanged?.Invoke();
    }
}