using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal class ProjectEntry(string path, string kind, params ProjectEntry[] children)
{
    public string Path { get; } = path;
    public string Name { get; } = path[(path.LastIndexOf('/') + 1)..];
    public string Kind { get; } = kind;
    public ProjectEntry[] Children { get; } = children;
}

[BindableModel]
internal partial class TreeModel : ObservableObject
{
    public ProjectEntry[] Roots { get; } =
    [
        new("Views", "Каталог",
            new ProjectEntry("Views/MainView.html", "HTML"),
            new ProjectEntry("Views/MainView.css", "CSS")),
        new("ViewModels", "Каталог", new ProjectEntry("ViewModels/MainViewModel.cs", "C#")),
        new("Program.cs", "C#")
    ];

    public TreeModel() => Selected = Roots[0];

    [ObservableProperty]
    public partial ProjectEntry Selected { get; set; }
}