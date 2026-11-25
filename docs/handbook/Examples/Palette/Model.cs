using CommunityToolkit.Mvvm.ComponentModel;

namespace Domleaf.Handbook;

[BindableModel]
internal sealed record Palette(string Name, string Paper, string Ink, string Accent);

[BindableModel]
internal sealed partial class PaletteModel : ObservableObject
{
    public PaletteModel()
    {
        Selected = Items[0];
        HandlePlaybackKey = TogglePlayback;
    }

    public Palette[] Items { get; } =
    [
        new("Ирис", "#cec1ff", "#241b39", "#7454ae"),
        new("Киноварь", "#ffb389", "#3a201c", "#bb4227"),
        new("Шалфей", "#c3d9ac", "#243727", "#57815d")
    ];

    public IReadOnlyList<string> Angles { get; } =
        Enumerable.Range(0, 18).Select(step => $"{step * 10}deg").ToArray();

    public Action<DomEvent> HandlePlaybackKey { get; }

    [ObservableProperty]
    public partial Palette Selected { get; set; }

    [ObservableProperty]
    public partial string Mode { get; set; } = "orbit";

    [ObservableProperty]
    public partial bool Playing { get; set; }

    private void TogglePlayback(DomEvent e)
    {
        const EventModifiers locks = EventModifiers.CapsLock | EventModifiers.NumLock;
        if (e.IsComposing || (e.Modifiers & ~locks) != 0 || e.Key is not ("Enter" or " "))
        {
            return;
        }

        e.PreventDefault();
        if (!e.Repeat)
        {
            Playing = !Playing;
        }
    }
}