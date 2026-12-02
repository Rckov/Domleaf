using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Binding;
using Domleaf.Dialogs;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services;
using Domleaf.Storage;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal partial class HandbookViewModel : ObservableObject
{
    private readonly Stack<(string Page, string Query, string Sdk)> _history = new();
    private TopicCatalog _catalog;
    private string _query = "";
    private string _sdk = "cs";

    internal HandbookViewModel(SettingsViewModel settings)
    {
        Settings = settings;
        _catalog = new TopicCatalog(settings.Ui);
        Settings.PropertyChanged += OnSettingsChanged;
    }

    internal event Action? PageChanged;
    internal SettingsViewModel Settings { get; }
    internal IWindowDialogs Dialogs { private get; set; } = null!;

    public string Page { get; private set; } = "home";
    public Topic[] Topics => _catalog.Topics;
    public Topic First => Topics.First(topic => topic.Key == "first");
    public Topic Diagnostics => Topics.First(topic => topic.Key == "diagnostics");
    public Topic[] Fundamentals => _catalog.Fundamentals;
    public Topic[] Results => _catalog.Search(_query);
    public ApiGroup[] ApiGroups => TopicCatalog.ApiGroups(Sdk);
    public ApiGroup? CurrentApi => Page.StartsWith("api/", StringComparison.Ordinal)
        ? ApiGroups.First(group => group.Name == Page[4..]) : null;
    public ApiGroup[] ApiResults
    {
        get
        {
            if (Page != "search")
            {
                return [];
            }
            string[] terms = Query.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
            var groups = TopicCatalog.ApiGroups("cs").Concat(TopicCatalog.ApiGroups("cpp"));
            return [.. groups.Where(group => terms.All(term => group.Name.Contains(term, StringComparison.OrdinalIgnoreCase)
                || group.Members.Any(member => member.Name.Contains(term, StringComparison.OrdinalIgnoreCase))))];
        }
    }
    public Topic? CurrentTopic { get; private set; }
    public ArticleSection[] Sections { get; private set; } = [];
    public string Problem { get; internal set => SetProperty(ref field, value); } = "";

    [ObservableProperty]
    public partial string ProjectTitle { get; set; } = "My project";

    [ObservableProperty]
    public partial bool SettingsOpen { get; private set; }

    [RelayCommand]
    private void ShowSettings()
    {
        SettingsOpen = true;
    }

    [RelayCommand]
    private void CloseSettings()
    {
        SettingsOpen = false;
    }

    public string Sdk
    {
        get => _sdk;
        set
        {
            if (value is not ("cs" or "cpp") || value == _sdk)
            {
                return;
            }

            _sdk = value;
            RefreshPage();
        }
    }

    public string Query
    {
        get => _query;
        set
        {
            if (SettingsOpen || _query == value)
            {
                return;
            }

            bool enteringSearch = Page != "search" && !string.IsNullOrWhiteSpace(value);
            if (enteringSearch)
            {
                _history.Push((Page, _query, _sdk));
                Page = "search";
            }

            _query = value;
            if (Page == "search" && string.IsNullOrWhiteSpace(value))
            {
                Back();
                return;
            }

            RefreshPage();
            if (enteringSearch)
            {
                PageChanged?.Invoke();
            }
        }
    }

    [RelayCommand]
    private void OpenApi(ApiGroup group)
    {
        OpenPage("api/" + group.Name, group.Sdk);
    }

    [RelayCommand]
    private void Navigate(string key) => OpenPage(key, Sdk);

    private void OpenPage(string key, string sdk)
    {
        if (SettingsOpen || key == Page)
        {
            return;
        }

        if (key is not ("home" or "api") && !Topics.Any(topic => topic.Key == key)
            && !(key.StartsWith("api/", StringComparison.Ordinal) && TopicCatalog.ApiGroups(sdk).Any(group => group.Name == key[4..])))
        {
            throw new ArgumentOutOfRangeException(nameof(key), key, null);
        }

        _history.Push((Page, _query, _sdk));
        Page = key;
        _sdk = sdk;
        _query = "";
        RefreshPage();
        PageChanged?.Invoke();
    }

    [RelayCommand]
    private void Back()
    {
        (Page, _query, _sdk) = _history.TryPop(out var previous) ? previous : ("home", "", _sdk);
        RefreshPage();
        PageChanged?.Invoke();
    }

    [RelayCommand]
    private void ResetTitle()
    {
        ProjectTitle = "My project";
    }

    [RelayCommand]
    private async Task SaveProjectAsync()
    {
        string sdk = Sdk;
        Problem = "";
        try
        {
            using IStorageFile? destination = await Dialogs.SaveFileAsync(new FileSaveOptions
            {
                Title = Settings.Ui["SaveProject"],
                SuggestedFileName = $"FirstWindow-{sdk}.zip",
                DefaultExtension = "zip",
                FileTypeChoices = [new FileTypeFilter { DisplayName = "ZIP", Extensions = ["zip"] }]
            });
            if (destination is null)
            {
                return;
            }

            await StarterProject.SaveAsync(destination, sdk);
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or DomleafException)
        {
            Problem = error.Message;
        }
    }

    private void OnSettingsChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(SettingsViewModel.Language))
        {
            _catalog = new TopicCatalog(Settings.Ui);
            RefreshPage();
        }
    }

    private void RefreshPage()
    {
        CurrentTopic = Topics.FirstOrDefault(topic => topic.Key == Page);
        Sections = CurrentTopic is null ? [] : ArticleGuide.Create(Page, Settings.Ui, Sdk == "cs");
        OnPropertyChanged(string.Empty);
    }
}