using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Windows.Input;
using Domleaf;

namespace StarterApp._1;

[BindableModel]
internal sealed class MainViewModel(Dispatcher dispatcher) : INotifyPropertyChanged, ICommand
{
    private string _folder = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    private string _status = "Enter a folder and choose Load files.";
    private bool _loading;
    private string? _selectedFile;

    public event PropertyChangedEventHandler? PropertyChanged;

    public event EventHandler? CanExecuteChanged;

    public string Folder
    {
        get => _folder;
        set
        {
            _folder = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Folder)));
        }
    }

    public string Status
    {
        get => _status;
        set
        {
            _status = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Status)));
        }
    }

    public bool IsLoading => _loading;

    public string? SelectedFile
    {
        get => _selectedFile;
        set
        {
            _selectedFile = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(SelectedFile)));
        }
    }

    public ObservableCollection<string> Files { get; } = [];

    public ICommand LoadFiles => this;

    bool ICommand.CanExecute(object? parameter) => !_loading;

    void ICommand.Execute(object? parameter)
    {
        _loading = true;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(IsLoading)));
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
                PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(IsLoading)));
                CanExecuteChanged?.Invoke(this, EventArgs.Empty);
            });
        });
    }
}