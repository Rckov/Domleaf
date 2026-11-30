using Domleaf.Binding;
using Domleaf.Threading;
using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Windows.Input;
using Domleaf;

namespace StarterApp._1;

[BindableModel]
internal sealed partial class MainViewModel(Dispatcher dispatcher) : INotifyPropertyChanged, ICommand
{
    private bool _loading;

    public event PropertyChangedEventHandler? PropertyChanged;

    public event EventHandler? CanExecuteChanged;

    public string Folder
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Folder)));
        }
    } = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

    internal void Report(string diagnostic) => Status = diagnostic;

    public string Status
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Status)));
        }
    } = "Enter a folder and choose Load files.";

    public string? SelectedFile
    {
        get;
        set
        {
            field = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(SelectedFile)));
        }
    }

    public ObservableCollection<string> Files { get; } = [];

    public ICommand LoadFiles => this;

    bool ICommand.CanExecute(object? parameter) => !_loading;

    void ICommand.Execute(object? parameter)
    {
        _loading = true;
        CanExecuteChanged?.Invoke(this, EventArgs.Empty);
        Status = "Loading files...";
        string folder = Folder;
        ThreadPool.QueueUserWorkItem(_ =>
        {
            string[] files = [];
            string status;
            try
            {
                files = Directory.GetFiles(folder);
                status = $"{files.Length} files";
            }
            catch (Exception exception) when (exception is IOException or UnauthorizedAccessException or ArgumentException)
            {
                status = exception.Message;
            }

            dispatcher.Post(() =>
            {
                SelectedFile = null;
                Files.Clear();
                foreach (string file in files)
                {
                    Files.Add(Path.GetFileName(file));
                }

                Status = status;
                _loading = false;
                CanExecuteChanged?.Invoke(this, EventArgs.Empty);
            });
        });
    }
}