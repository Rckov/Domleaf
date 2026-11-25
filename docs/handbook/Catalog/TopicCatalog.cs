namespace Domleaf.Handbook;

internal sealed class TopicCatalog
{
    private readonly Dictionary<string, Topic> _byKey;

    internal TopicCatalog(Application app, SettingsViewModel settings)
    {
        TopicDefinition[] definitions =
        [
            new("Palette", "Graphics", "combo-box",
                "combo-box PaletteModel on:input list-box list-item Selected выбор цвета выпадающий список F4 @keyframes animation transform анимация постер афиша движение пауза CSS",
                "<combo-box", () => new PaletteModel()),
            new("Moire", "Graphics", "repeating-linear-gradient",
                "moire moiré муар печать оптика полосы штриховка transform rotate angle overlay CSS 条纹",
                "<section class=\"moire-press\"", () => new MoireModel()),
            new("Tree", "ControlsGroup", "tree-view",
                "tree-view tree-item tree-toggle aria-expanded ProjectEntry children Roots дерево иерархия файлы",
                "<tree-view", () => new TreeModel()),
            new("Input", "Data", "bind:value",
                "input text ввод редактирование two-way двусторонняя привязка INotifyPropertyChanged PropertyModel",
                "<input", () => new InputModel()),
            new("Condition", "Data", "template if",
                "bind:checked checkbox boolean template if видимость условие флаг",
                "<template if=", () => new ConditionModel()),
            new("Selection", "ControlsGroup", "list-box",
                "template each Items IList ObservableCollection size at выбор коллекции список",
                "<list-box", () => new SelectionModel()),
            new("Command", "Interaction", "on:click",
                "RelayCommand Action ICommand CanExecute bind_command command кнопка событие",
                "<button", () => new CommandModel()),
            new("Tabs", "ControlsGroup", "tab-control",
                "tab-item tab-panel tab-list bind:value вкладки навигация клавиатура",
                "<tab-control", () => new TabsModel()),
            new("Focus", "Interaction", "on:keydown",
                "QuerySelector query_selector Focus PreventDefault prevent_default DOM клавиатура Escape DomEvent",
                "<input id=\"editor\"", () => new FocusModel()),
            new("Dispatch", "ApplicationGroup", "Dispatcher.Post",
                "async dispatcher post поток очередь фоновые операции",
                "<button", () => new DispatchModel(app)),
            new("Window", "ApplicationGroup", "Application",
                "show Run Quit Close close quit WindowOptions DataContext ресурсы жизненный цикл ошибки диагностика ProblemReported on_problem WindowChrome.Custom WindowChrome::custom data-window-drag data-window-action minimize maximize close рамка окна заголовок chrome title bar 窗框 标题栏"),
            new("Resources", "ApplicationGroup", "memory:/",
                "IResourceProvider EmbeddedResourceProvider ResourceLoader RCDATA csproj rc css link stylesheet memory"),
        ];

        Topics = [.. definitions.Select(definition => new Topic(definition, settings))];
        _byKey = Topics.ToDictionary(topic => topic.Key, StringComparer.Ordinal);
        Groups =
        [
            .. Topics.GroupBy(topic => topic.Definition.GroupKey)
                .Select(group => new TopicGroup(settings, group.Key, group.Key, [.. group]))
        ];
        GalleryGroups =
        [
            Gallery("selection", "SelectionGroup", "Tree", "Tabs", "Selection"),
            Gallery("input", "InputGroup", "Input", "Condition"),
            Gallery("actions", "ActionsGroup", "Command", "Focus", "Dispatch"),
        ];

        TopicGroup Gallery(string key, string title, params string[] entries) =>
            new(settings, key, title, [.. entries.Select(name => _byKey[name])]);
    }

    internal Topic[] Topics { get; }
    internal TopicGroup[] Groups { get; }
    internal TopicGroup[] GalleryGroups { get; }
    internal Topic this[string key] => _byKey[key];

    internal Topic[] Search(string query)
    {
        string term = query.Trim();
        return term.Length == 0 ? Topics : [.. Topics.Where(topic => topic.Matches(term))];
    }

    internal void RefreshLanguage()
    {
        foreach (Topic topic in Topics)
        {
            topic.RefreshLanguage();
        }

        foreach (TopicGroup group in Groups.Concat(GalleryGroups))
        {
            group.RefreshLanguage();
        }
    }
}