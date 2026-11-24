using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class Topic(HandbookPreferences preferences, string key, string group, string title, string api, string instruction,
                            string contract, string difference, string keywords, Func<object>? create = null,
                            string fragmentStart = "") : INotifyPropertyChanged
{
    private readonly string _searchText = $"{key} {api} {keywords} " +
        string.Join(" ", new[] { title, group, instruction, contract, difference }.SelectMany(text =>
            new[] { text, HandbookPreferences.Translate(text, "en"), HandbookPreferences.Translate(text, "zh-Hans") }));
    public event PropertyChangedEventHandler? PropertyChanged;
    public string Key => key;
    internal string GroupKey => group;
    public string Group => preferences.Translate(group);
    public string Title => preferences.Translate(title);
    public string Api => api;
    public string Instruction => preferences.Translate(instruction);
    public string Contract => preferences.Translate(contract);
    public string Difference => preferences.Translate(difference);
    internal Func<object>? CreateModel => create;
    internal string Tag => "demo-" + Key.ToLowerInvariant();

    internal bool Matches(string query) => _searchText.Contains(query.Trim(), StringComparison.OrdinalIgnoreCase);
    internal void RefreshLanguage() => PropertyChanged?.Invoke(this, new(null));

    internal string Excerpt(string html)
    {
        var lines = html.ReplaceLineEndings("\n").Split('\n');
        int first = Array.FindIndex(lines, line => line.TrimStart().StartsWith(fragmentStart, StringComparison.Ordinal));
        if (first < 0) throw new InvalidDataException($"В {Key}/Demo.html отсутствует начало фрагмента {fragmentStart}.");
        int indent = lines[first].Length - lines[first].TrimStart().Length;
        string tag = fragmentStart[1..].Split(' ')[0];
        int last = tag == "input" ? first :
            Array.FindIndex(lines, first, line => line.Contains($"</{tag}>", StringComparison.Ordinal));
        if (last < 0) throw new InvalidDataException($"В {Key}/Demo.html отсутствует </{tag}>.");
        return string.Join("\n", lines[first..(last + 1)].Select(line => line.Length >= indent ? line[indent..] : ""));
    }

    internal static Topic[] Catalog(Application app, HandbookPreferences preferences)
    {
        return
        [
            new(preferences, "Palette", "Графика и движение", "Кинетический плакат", "combo-box",
                "Выберите композицию и нажмите «Воспроизвести». Смените палитру на ходу или остановите рисунок на выбранном кадре.",
                "Список записывает объект палитры в Selected. Шаблон each строит 18 контуров. Свойство Mode выбирает их расположение, а Playing переключает animation-play-state. Время между кадрами отсчитывает CSS.",
                "В C# палитры — записи, а углы доступны через IList. В C++ коллекции реализуют size и at, выбранный объект удерживает shared_ptr. Обе модели описывают настройки. Таймер в модели для воспроизведения не нужен.",
                "combo-box PaletteModel on:input list-box list-item Selected выбор цвета выпадающий список F4 @keyframes animation transform анимация постер афиша движение пауза CSS", () => new PaletteModel(), "<combo-box"),
            new(preferences, "Moire", "Графика и движение", "Муар", "repeating-linear-gradient",
                "Сравните углы 6°, 14° и 28°. При малом угле видны широкие полосы, при большом — частая сетка.",
                "Оба слоя используют одинаковый градиент: 2 пикселя туши и 4 прозрачных пикселя. Нижняя штриховка неподвижна. Выбор в list-box записывает угол в Angle, а привязка в style поворачивает верхнюю штриховку.",
                "Обе модели хранят угол вместе с единицей CSS, например 14deg. C# уведомляет об изменении через PropertyChanged. В C++ bind связывает Angle с полем модели и сообщает о записи.",
                "moire moiré муар печать оптика полосы штриховка transform rotate angle overlay CSS 条纹", () => new MoireModel(), "<section class=\"moire-press\""),
            new(preferences, "Tree", "Элементы управления", "Дерево проекта", "tree-view",
                "Разверните Views и выберите файл. Рядом появятся его путь и тип.",
                "each перечисляет верхний уровень, а children указывает коллекцию потомков. Стрелка вправо раскрывает ветвь, влево — сворачивает. bind:value записывает в Selected выбранный узел.",
                "В C# корневые и дочерние узлы хранятся в массивах. В C++ каждая коллекция предоставляет size и at, а Selected удерживает shared_ptr на ProjectEntry.",
                "tree-view tree-item tree-toggle aria-expanded ProjectEntry children Roots дерево иерархия файлы", () => new TreeModel(), "<tree-view"),
            new(preferences, "Input", "Данные", "Поле ввода", "bind:value",
                "Измените название проекта. Справа появится новое значение свойства Title.",
                "Укажите в bind:value путь к доступному для записи свойству. Подстановка в фигурных скобках читает это же свойство. Пустое поле записывает пустую строку.",
                "В C# генератор открывает публичный setter, а PropertyChanged сообщает об изменении. В C++ bind связывает имя с полем модели. При записи через эту привязку PropertyModel отправляет уведомление сам.",
                "input text ввод редактирование two-way двусторонняя привязка INotifyPropertyChanged PropertyModel", () => new InputModel(), "<input"),
            new(preferences, "Condition", "Данные", "Условный блок", "template if",
                "Поставьте флажок, чтобы развернуть подробности. Снимите его и проверьте, что блок исчез.",
                "bind:checked записывает состояние флажка. Если условие if истинно, движок создаёт содержимое template. При смене на false он убирает его из документа.",
                "В обеих моделях Expanded имеет тип bool. Оболочка .NET записывает свойство, C++ преобразует ввод при записи в зарегистрированное поле.",
                "bind:checked checkbox boolean template if видимость условие флаг", () => new ConditionModel(), "<template if="),
            new(preferences, "Selection", "Элементы управления", "Выбор из списка", "list-box",
                "Выберите строку мышью или переведите фокус на список и нажмите стрелку вниз.",
                "each повторяет list-item для значений Items. Выбор строки записывает в Choice её элемент коллекции. Если коллекция содержит объекты, выбранным значением будет сам объект.",
                "C# может перечислять массивы и другие реализации IList. В C++ движок обращается к модели коллекции через size и at. Для меняющейся .NET-коллекции подойдёт ObservableCollection, для C++ после внешнего изменения вызывают changed.",
                "template each Items IList ObservableCollection size at выбор коллекции список", () => new SelectionModel(), "<list-box"),
            new(preferences, "Command", "Взаимодействие", "Команда кнопки", "on:click",
                "Нажмите кнопку несколько раз. Каждый вызов команды увеличивает Count на единицу.",
                "Значение on:click именует команду модели. Для команды с параметром допустим один аргумент, например Open(item). Вычисления выполняются в модели.",
                "Action в C# достаточно для всегда доступной команды. У ICommand можно задать CanExecute. В C++ bind_command регистрирует обработчик и при необходимости предикат доступности.",
                "Action ICommand CanExecute bind_command command кнопка событие", () => new CommandModel(), "<button"),
            new(preferences, "Tabs", "Элементы управления", "Переключение вкладок", "tab-control",
                "Переключите вкладку мышью или стрелкой. Сверьте выбранное значение со свойством Section.",
                "Поместите tab-list и панели непосредственно в tab-control. Значения value у вкладки и панели должны совпадать. Если связанное значение не соответствует доступной вкладке, все панели будут скрыты.",
                "Обе модели хранят строковый ключ. Инициализация значением view открывает первую панель. Для чтения выбора из обработчика привяжите on:input к самому tab-control.",
                "tab-item tab-panel tab-list bind:value вкладки навигация клавиатура", () => new TabsModel(), "<tab-control"),
            new(preferences, "Focus", "Взаимодействие", "Возврат фокуса", "on:keydown",
                "Установите курсор в поле заметки и нажмите Escape. Продолжите печатать в поле фильтра.",
                "Ищите узел в Document текущего события. Ссылка на узел действительна для DOM-операций только в пределах этого вызова на потоке интерфейса.",
                "Модель C# предоставляет Action<DomEvent>. В C++ bind_command принимает функцию с отдельным параметром DomEvent&. Обе реализации находят поле по CSS-селектору и передают ему фокус.",
                "QuerySelector query_selector Focus PreventDefault prevent_default DOM клавиатура Escape DomEvent", () => new FocusModel(), "<input id=\"editor\""),
            new(preferences, "Dispatch", "Приложение", "Очередь интерфейса", "Dispatcher.Post",
                "Отправьте текст в очередь и измените черновик. В Delivered останется текст на момент отправки.",
                "Post планирует действие на потоке интерфейса. Этот вызов доступен и из фонового потока. Читайте поля интерфейса до запуска фоновой работы, а результат применяйте в переданной функции.",
                "В .NET вызывают Dispatcher.Post, в C++ — Application::post. После завершения цикла оба возвращают false. Прежде чем разрушить Application в C++, завершите потоки, которые ещё могут вызвать post.",
                "async dispatcher post поток очередь фоновые операции", () => new DispatchModel(app), "<button"),
            new(preferences, "Window", "Приложение", "Окно и цикл событий", "Application",
                "Откройте стартовую страницу в собственном окне и передайте ей модель.",
                "Точки входа ниже взяты из актуальных шаблонов. В .NET шаблон открывает каталог файлов, в C++ — страницу приветствия. В обоих случаях сначала создают модель и окно, затем запускают цикл событий.",
                "Для .NET нужен STA-поток, Window принимает путь ресурса и DataContext. В C++ Application инициализирует COM, show принимает URI и shared_ptr. Один экземпляр Application владеет циклом событий процесса.",
                "show Run Quit Close close quit WindowOptions DataContext ресурсы жизненный цикл ошибки диагностика ProblemReported on_problem WindowChrome.Custom WindowChrome::custom data-window-drag data-window-action minimize maximize close рамка окна заголовок chrome title bar 窗框 标题栏"),
            new(preferences, "Resources", "Приложение", "Встроенные ресурсы", "memory:/",
                "Добавьте HTML и CSS в сборку, чтобы приложение находило их из любого рабочего каталога.",
                "В шаблоне C# файлы Views получают имена ресурсов с прямым слешем. В шаблоне C++ идентификатор RCDATA совпадает с путём. Относительная ссылка на таблицу стилей разрешается от URI страницы.",
                "По умолчанию .NET читает ресурсы входной сборки, а C++ — ресурсы EXE. Для собственного хранилища передайте IResourceProvider в конструктор .NET или ResourceLoader в C++. Ошибку отсутствующего ресурса смотрите в ProblemReported или on_problem.",
                "IResourceProvider EmbeddedResourceProvider ResourceLoader RCDATA csproj rc css link stylesheet memory")
        ];
    }
}

[BindableModel]
internal sealed class TopicGroup(HandbookPreferences preferences, string key, string title, Topic[] entries) : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;
    public string Key => key;
    public string Title => preferences.Translate(title);
    public Topic[] Entries => entries;
    internal void RefreshLanguage() => PropertyChanged?.Invoke(this, new(nameof(Title)));
}
