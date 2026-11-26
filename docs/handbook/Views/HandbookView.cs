using Domleaf.Handbook.ViewModels;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class HandbookView(HandbookViewModel model)
{
    public HandbookViewModel Model { get; } = model;
    public SettingsViewModel Settings => Model.Settings;
    public bool ReducedMotion { get; } = WindowAppearance.ReducedMotion;
    public Action<DomEvent> RevealFocus { get; } = ReadingPane.RevealFocus;
    public Action<DomEvent> ScrollPage { get; } = ReadingPane.ScrollPage;
}