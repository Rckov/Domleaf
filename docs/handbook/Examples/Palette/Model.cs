using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed record Palette(string Name, string Paper, string Ink, string Accent);

[BindableModel]
internal sealed class PaletteModel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public Palette[] Items { get; } =
    [
        new("Ирис", "#cec1ff", "#241b39", "#7454ae"),
        new("Киноварь", "#ffb389", "#3a201c", "#bb4227"),
        new("Шалфей", "#c3d9ac", "#243727", "#57815d")
    ];

    public IReadOnlyList<string> Angles { get; } = Array.AsReadOnly(
        Enumerable.Range(0, 18).Select(step => $"{step * 10}deg").ToArray());

    public PaletteModel() => Selected = Items[0];

    public Palette Selected
    {
        get;
        set { field = value; Changed(); }
    }

    public string Mode
    {
        get;
        set { field = value; Changed(); }
    } = "orbit";

    public bool Playing
    {
        get;
        set { field = value; Changed(); }
    }

    public Action<DomEvent> HandlePlaybackKey => e =>
    {
        if (e.Code != "Space" && e.Key != "Enter") return;
        e.PreventDefault();
        if (!e.Repeat) Playing = !Playing;
    };

    private void Changed([CallerMemberName] string? property = null) =>
        PropertyChanged?.Invoke(this, new(property));
}
