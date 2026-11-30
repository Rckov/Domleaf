using Domleaf.Binding;
using CommunityToolkit.Mvvm.ComponentModel;
using Domleaf.Desktop;
using Domleaf.Dom;
using Domleaf.Handbook.ViewModels;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class HandbookView(HandbookViewModel model, PlatformPreferencesSnapshot appearance) : ObservableObject
{
    public HandbookViewModel Model { get; } = model;
    public SettingsViewModel Settings => Model.Settings;
    private bool _reducedMotion = appearance.ReducedMotion == true;
    public bool ReducedMotion => _reducedMotion;
    internal void ApplyAppearance(object? sender, PlatformPreferencesSnapshot current)
    {
        SetProperty(ref _reducedMotion, current.ReducedMotion == true, nameof(ReducedMotion));
    }

    public Action<DomEvent> RevealFocus { get; } = ReadingPane.RevealFocus;
    public Action<DomEvent> ScrollPage { get; } = ReadingPane.ScrollPage;
}
