using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf.Binding;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.Services;

namespace Domleaf.Handbook.ViewModels;

[BindableModel]
internal partial class HandbookViewModel : ObservableObject
{
    private readonly Stack<(string Page, string Query, string Sdk)> _history = new();
    private TopicCatalog _catalog;
    private string _defaultProjectName;
    private string _query = "";
    private string _sdk = "cs";

    internal HandbookViewModel(SettingsViewModel settings)
    {
        Settings = settings;
        _catalog = new TopicCatalog(settings.Ui);
        _defaultProjectName = settings.Ui["DefaultProjectName"];
        ProjectTitle = _defaultProjectName;
        RefreshPage();
        Settings.PropertyChanged += OnSettingsChanged;
    }

    internal event Action? PageChanged;
    internal SettingsViewModel Settings
    {
        get;
    }

    public string Page { get; private set; } = "home";
    #region Files
    public HandbookFile[] Files
    {
        get;
    } =
    [
        new("Views", new HandbookFile("Handbook.html"), new HandbookFile("Handbook.css")),
        new("Localization", new HandbookFile("Articles.json"), new HandbookFile("Ui.json")),
        new("Program.cs")
    ];
    #endregion

    [ObservableProperty]
    public partial bool MenuExpanded { get; private set; } = true;

    [RelayCommand]
    private void ToggleMenu() => MenuExpanded = !MenuExpanded;

    public bool CanGoBack => _history.Count != 0;
    public Topic Markup => _catalog.Markup;
    public Topic[] Topics => _catalog.Topics;
    public Topic[][] OverviewGroups => _catalog.OverviewGroups;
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
            var groups = TopicCatalog.Sdks.SelectMany(TopicCatalog.ApiGroups);
            return [.. groups.Where(group => terms.All(term => group.Name.Contains(term, StringComparison.OrdinalIgnoreCase)
                || group.Members.Any(member => member.Name.Contains(term, StringComparison.OrdinalIgnoreCase))))];
        }
    }
    public Topic? CurrentTopic
    {
        get; private set;
    }
    public ArticleSection[] Sections { get; private set; } = [];
    public string Problem { get; internal set => SetProperty(ref field, value); } = "";

    #region ProjectTitle
    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ResetTitleCommand))]
    public partial string ProjectTitle
    {
        get; set;
    }
    #endregion

    #region SelectedSample
    [ObservableProperty]
    public partial string SelectedSample { get; set; } = "reader";
    #endregion

    [ObservableProperty]
    public partial bool SettingsOpen
    {
        get; private set;
    }

    [ObservableProperty]
    public partial bool NoticeVisible
    {
        get; internal set;
    }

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

    public SourceFile BindingModel => Sdk switch
    {
        "cs" => SourceFile.Excerpt("ViewModels/HandbookViewModel.cs", "ProjectTitle"),
        "cpp" => new("Project.hpp", """
            #include <domleaf/observable_model.hpp>

            struct Project : domleaf::ObservableModel {
                explicit Project(domleaf::Application& app) : ObservableModel(app) {
                    define_property<std::string>("ProjectTitle", "Release plan");
                }
            };
            """, "cpp"),
        "py" => new("project.py", """
            from domleaf import Model

            class Project(Model):
                ProjectTitle: str = "Release plan"
            """, "py"),
        "java" => new("Project.java", """
            import java.util.NoSuchElementException;
            import org.domleaf.Model;

            class Project extends Model {
                private String title = "Release plan";

                @Override
                public Object read(String name) {
                    if (name.equals("ProjectTitle")) return title;
                    throw new NoSuchElementException(name);
                }

                @Override
                public void write(String name, Object value) {
                    if (!name.equals("ProjectTitle")) throw new NoSuchElementException(name);
                    title = (String) value;
                    changed(name);
                }
            }
            """, "java"),
        _ => throw new InvalidOperationException(Sdk)
    };

    public SourceFile RoleModel => SourceFile.ForSdk(Sdk, "SelectedSample");
    public SourceFile FilesModel => SourceFile.ForSdk(Sdk, "Files");


    public string Sdk
    {
        get => _sdk;
        set
        {
            if (!TopicCatalog.Sdks.Contains(value) || value == _sdk)
            {
                return;
            }

            _sdk = value;
            if (Page == "markup")
            {
                OnPropertyChanged(nameof(Sdk));
                OnPropertyChanged(nameof(RoleModel));
                OnPropertyChanged(nameof(FilesModel));
            }
            else
            {
                RefreshPage();
            }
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

        if (key is not ("home" or "api" or "markup") && !Topics.Any(topic => topic.Key == key)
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

    #region RestoreName
    private bool CanResetTitle() => ProjectTitle != _defaultProjectName;

    [RelayCommand(CanExecute = nameof(CanResetTitle))]
    private void ResetTitle()
    {
        ProjectTitle = _defaultProjectName;
    }
    #endregion

    private void OnSettingsChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(SettingsViewModel.Language))
        {
            bool edited = CanResetTitle();
            _defaultProjectName = Settings.Ui["DefaultProjectName"];
            if (!edited)
            {
                ResetTitle();
            }
            else
            {
                ResetTitleCommand.NotifyCanExecuteChanged();
            }
            _catalog = new TopicCatalog(Settings.Ui);
            RefreshPage();
        }
    }

    private void RefreshPage()
    {
        CurrentTopic = Page == "markup" ? _catalog.Markup : Topics.FirstOrDefault(topic => topic.Key == Page);
        Sections = CurrentTopic is null ? [] : ArticleGuide.Create(Page, Settings.Ui, Sdk);
        OnPropertyChanged(string.Empty);
    }
}