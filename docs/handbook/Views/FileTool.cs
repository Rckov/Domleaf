using System.Windows.Input;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class FileTool
{
    public string Label { get; set; } = "";
    public string Icon { get; set; } = "";
    public ICommand? Command { get; set; }
    public Action<DomEvent> ActivateButton { get; } = Keyboard.ActivateButton;
}