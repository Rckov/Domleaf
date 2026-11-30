using Domleaf;
using Domleaf.Dialogs;
using Domleaf.Storage;
using Domleaf.Windowing;

namespace StarterApp._1;

internal sealed partial class MainViewModel
{
    private IStorageFile? _document;
    private byte[] _contents = [];
    private Window _window = null!;
    private Application _app = null!;

    internal void Attach(Application app, Window window)
    {
        _app = app;
        _window = window;
        window.Opened += (_, _) => UpdateTitle();
        window.SizeChanged += (_, _) => UpdateTitle();
        app.Preferences.Changed += (_, _) => UpdateTitle();
        window.Closed += (_, _) => _document?.Dispose();
        window.Closing += async (_, decision) =>
        {
            if (_document == null) return;
            using var deferral = decision.GetDeferral();
            try
            {
                decision.Cancel = await window.Dialogs.ShowMessageAsync(new MessageOptions
                    { Text = "Close this document?", Buttons = MessageButtons.YesNo }) != MessageResult.Yes;
            }
            catch (OperationCanceledException) {}
            catch (DomleafException error) { decision.Cancel = true; Report(error.Message); }
        };
    }

    private void UpdateTitle()
    {
        var prefs = _app.Preferences.Current;
        _window.Title = $"Folder browser | {_window.ClientSize?.Width:0} px | {prefs.Theme} | reduced motion {prefs.ReducedMotion?.ToString() ?? "unknown"}";
    }

    private async void Run(Func<Task> operation)
    {
        try { await operation(); }
        catch (OperationCanceledException) {}
        catch (Exception ex) { Report(ex.Message); }
    }

    public Action ChooseFolder => () => Run(async () =>
    {
        var folders = await _window.Dialogs.OpenFoldersAsync(new());
        foreach (var folder in folders)
            using (folder)
            {
                if (folder.TryGetLocalPath(out var path)) Folder = path;
                Status = folder.Name;
            }
    });

    public Action OpenDocument => () => Run(async () =>
    {
        var files = await _window.Dialogs.OpenFilesAsync(new());
        foreach (var file in files) await LoadDocumentAsync(file);
    });

    private async Task LoadDocumentAsync(IStorageFile file)
    {
        bool accepted = false;
        try
        {
            await using var input = await file.OpenReadAsync();
            var bytes = new byte[1024 * 1024 + 1];
            int count = await input.ReadAtLeastAsync(bytes, bytes.Length, throwOnEndOfStream: false);
            if (count == bytes.Length) throw new IOException("Choose a file of at most 1 MiB.");
            _contents = bytes[..count];
            _document?.Dispose();
            _document = file;
            accepted = true;
            Status = $"{file.Name} ({count} bytes)";
        }
        finally
        {
            if (!accepted) file.Dispose();
        }
    }

    public Action SaveCopy => () => Run(async () =>
    {
        if (_document == null) { Status = "Open a file first."; return; }
        var contents = _contents;
        using var file = await _window.Dialogs.SaveFileAsync(new() { SuggestedFileName = _document.Name });
        if (file == null) return;
        await using var output = await file.OpenWriteAsync(StorageWriteMode.Replace);
        await output.WriteAsync(contents);
        await output.FlushAsync();
        Status = $"Saved {file.Name}";
    });

    public Action RevealDocument => () => Run(async () =>
    {
        if (_document != null) Status = (await _app.Desktop.RevealAsync(_document)).ToString();
        else Status = "Open a file first.";
    });
    public Action OpenWebsite => () => Run(() => _app.Desktop.OpenUriAsync(new Uri("https://example.org/")));
    public Action CopyStatus => () => Run(() => _window.Clipboard.SetTextAsync(Status));
    public Action ReadClipboard => () => Run(async () => Status = await _window.Clipboard.GetTextAsync() ?? "No text available.");
}
