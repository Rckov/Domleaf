using System.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed class ProjectEntry(string path, string kind, params ProjectEntry[] children)
{
    public string Path { get; } = path;
    public string Name => Path[(Path.LastIndexOf('/') + 1)..];
    public string Kind { get; } = kind;
    public ProjectEntry[] Children { get; } = children;
}

[BindableModel]
internal sealed class TreeModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public ProjectEntry[] Roots { get; } =
    [
        new("Views", "Каталог",
            new ProjectEntry("Views/MainView.html", "HTML"),
            new ProjectEntry("Views/MainView.css", "CSS")),
        new("ViewModels", "Каталог", new ProjectEntry("ViewModels/MainViewModel.cs", "C#")),
        new("Program.cs", "C#")
    ];

    public TreeModel() => Selected = Roots[0];

    public ProjectEntry Selected
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Selected)));
        }
    }
}
