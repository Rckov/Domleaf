using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal record Palette(
    string Name,
    string Paper,
    string Ink,
    string Accent);

[BindableModel]
internal partial class PaletteModel : ObservableObject
{
    public PaletteModel() => Selected = Items[0];

    public Palette[] Items { get; } =
    [
        new("Ирис", "#cec1ff", "#241b39", "#7454ae"),
        new("Киноварь", "#ffb389", "#3a201c", "#bb4227"),
        new("Шалфей", "#c3d9ac", "#243727", "#57815d")
    ];

    public IReadOnlyList<string> Angles { get; } =
        Enumerable.Range(0, 18).Select(step => $"{step * 10}deg").ToArray();

    public Action TogglePlayback => () => Playing = !Playing;

    [ObservableProperty]
    public partial Palette Selected { get; set; }

    [ObservableProperty]
    public partial string Mode { get; set; } = "orbit";

    [ObservableProperty]
    public partial bool Playing { get; set; }
}