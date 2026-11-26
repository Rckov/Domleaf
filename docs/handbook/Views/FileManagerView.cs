using System.Windows.Input;
using Domleaf.Handbook.ViewModels;

namespace Domleaf.Handbook.Views;

[BindableModel]
internal class FileManagerView(FileManagerViewModel files)
{
    public FileManagerViewModel Files { get; } = files;
    public Action<DomEvent> EntryKey { get; } = e =>
    {
        if (e.Key == "Enter" && !e.IsComposing && !e.Repeat && Keyboard.Unmodified(e) && files.Selected is { } entry)
        {
            e.PreventDefault();
            if (files.OpenEntry.CanExecute(entry))
            {
                files.OpenEntry.Execute(entry);
            }
        }
    };
    public Action<DomEvent> InputKey => HandleInputKey;

    internal void Focus(Document document)
    {
        string selector = Files switch
        {
            { EditingName: true } => "#file-manager-name",
            { ConfirmingDelete: true } => "#file-manager-cancel",
            { EditingRoot: true } => "#file-manager-path",
            { HasRoot: true } => "#file-manager-entries",
            _ => "#file-manager-path"
        };
        document.QuerySelector(selector)?.Focus();
    }

    private void HandleInputKey(DomEvent e)
    {
        if (e.IsComposing || e.Repeat || !Keyboard.Unmodified(e))
        {
            return;
        }

        ICommand? command = e.Key switch
        {
            "Enter" => e.Parameter as ICommand,
            "Escape" when Files.EditingRoot || Files.EditingName => Files.Cancel,
            _ => null
        };
        if (command is not null)
        {
            e.PreventDefault();
            if (command.CanExecute(null))
            {
                command.Execute(null);
            }
        }
    }
}