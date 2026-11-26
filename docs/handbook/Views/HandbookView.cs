using System.Windows.Input;
using Domleaf.Handbook.Models;
using Domleaf.Handbook.ViewModels;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class HandbookView(HandbookViewModel model)
{
    public HandbookViewModel Model { get; } = model;
    public SettingsViewModel Settings => Model.Settings;
    public bool ReducedMotion { get; } = WindowAppearance.ReducedMotion;
    public Action<DomEvent> ActivateButton => OnButtonKeyDown;
    public Action<DomEvent> RevealFocus { get; } = ReadingPane.RevealFocus;
    public Action<DomEvent> ScrollPage { get; } = ReadingPane.ScrollPage;
    public Action<DomEvent> ActivateWindowButton { get; } = WindowKeys.Activate;

    private void OnButtonKeyDown(DomEvent e)
    {
        if (!Keyboard.Activate(e))
        {
            ReadingPane.ScrollPage(e);
            return;
        }

        switch (e.Parameter)
        {
            case Topic topic:
                Model.OpenTopicCommand.Execute(topic);
                break;
            case ICommand command when command.CanExecute(null):
                command.Execute(null);
                break;
        }
    }
}