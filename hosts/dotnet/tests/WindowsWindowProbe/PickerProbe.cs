using System.Runtime.InteropServices;
using Domleaf;
using Domleaf.Dialogs;
using Domleaf.Desktop;
using Domleaf.Storage;
using Domleaf.Windowing;

internal static partial class PickerProbe
{
    [LibraryImport("user32.dll", EntryPoint = "FindWindowW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint FindWindow(string? className, string title);
    [LibraryImport("user32.dll", EntryPoint = "FindWindowExW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint FindWindowEx(nint parent, nint after, string? className, string? title);
    [LibraryImport("user32.dll", EntryPoint = "SetWindowTextW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial int SetText(nint control, string path);
    [LibraryImport("user32.dll")]
    private static partial nint GetDlgItem(nint window, int id);
    [LibraryImport("user32.dll")]
    private static partial int GetDlgCtrlID(nint window);
    [LibraryImport("user32.dll")]
    private static partial uint GetWindowThreadProcessId(nint window, out uint process);
    [LibraryImport("user32.dll", EntryPoint = "PostMessageW")]
    private static partial int PostMessage(nint window, uint message, nuint key, nint info);

    private static nint FindEdit(nint parent)
    {
        for (nint edit = 0; (edit = FindWindowEx(parent, edit, "Edit", null)) != 0;)
            if (GetDlgCtrlID(edit) is 1148 or 1152 or 1001) return edit;
        for (nint child = 0; (child = FindWindowEx(parent, child, null, null)) != 0;)
        {
            var found = FindEdit(child);
            if (found != 0) return found;
        }
        return 0;
    }
    private static async Task<nint> Panel(string title)
    {
        for (int i = 0; i < 200; ++i)
        {
            var hwnd = FindWindow("#32770", title);
            if (hwnd != 0 && GetWindowThreadProcessId(hwnd, out var process) != 0 && process == Environment.ProcessId) return hwnd;
            await Task.Delay(40);
        }
        throw new TimeoutException("Picker never appeared: " + title);
    }

    private static async Task Select(string title, string path)
    {
        var hwnd = await Panel(title);
        nint edit = 0, ok = 0;
        for (int i = 0; i < 50 && (edit == 0 || ok == 0); ++i)
        {
            edit = FindEdit(hwnd);
            ok = GetDlgItem(hwnd, 1);
            if (edit == 0 || ok == 0) await Task.Delay(40);
        }
        await Task.Delay(400);
        if (edit == 0 || ok == 0 || SetText(edit, path) == 0)
            throw new InvalidOperationException("Could not set picker filename.");
        await Task.Delay(200);
        if (PostMessage(ok, 0x00f5, 0, 0) == 0)
            throw new InvalidOperationException("Could not select fixture in COM picker.");
    }

    internal static int ForceStop()
    {
        using var app = new Application(new Assets());
        var owner = app.OpenWindow(new WindowOptions { Page = "probe.html" });
        Task<IReadOnlyList<IStorageFile>>? operation = null;
        string title = $"Domleaf picker force {Environment.ProcessId}";
        app.Dispatcher.Post(async () =>
        {
            await owner.WaitForOpenAsync();
            operation = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title });
            await Panel(title);
            app.Quit();
        });
        app.Run();
        if (operation?.IsCanceled != true || FindWindow("#32770", title) != 0)
            throw new InvalidOperationException("Force shutdown did not finish the operation and its panel.");
        Console.WriteLine("PASS force shutdown with active COM picker");
        return 0;
    }

    private static async Task VerifyUri(Application app)
    {
        using var listener = new System.Net.Sockets.TcpListener(System.Net.IPAddress.Loopback, 0);
        listener.Start();
        var port = ((System.Net.IPEndPoint)listener.LocalEndpoint).Port;
        var uri = new Uri($"http://127.0.0.1:{port}/" + Uri.EscapeDataString("Ω space \"quote\""));
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(12));
        await app.Desktop.OpenUriAsync(uri);
        using var client = await listener.AcceptTcpClientAsync(timeout.Token);
        using var stream = client.GetStream();
        using var reader = new StreamReader(stream, leaveOpen: true);
        var request = await reader.ReadLineAsync(timeout.Token);
        await stream.WriteAsync("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"u8.ToArray(), timeout.Token);
        if (request?.Split(' ').ElementAtOrDefault(1) is not { } path || Uri.UnescapeDataString(path) != "/Ω space \"quote\"")
            throw new InvalidDataException("URI data changed during Shell launch");
    }

    private static async Task VerifyOrderedIo(IStorageFile selected)
    {
        byte[] first = new byte[2 * 1024 * 1024], second = new byte[first.Length];
        Array.Fill(first, (byte)17);
        Array.Fill(second, (byte)93);
        await using (var output = await selected.OpenWriteAsync(StorageWriteMode.Replace))
        {
            var a = output.WriteAsync(first).AsTask();
            var b = output.WriteAsync(second).AsTask();
            await Task.WhenAll(a, b, output.FlushAsync());
        }
        await using (var input = await selected.OpenReadAsync())
        {
            byte[] actual = new byte[first.Length * 2];
            await input.ReadExactlyAsync(actual);
            if (!actual.AsSpan(0, first.Length).SequenceEqual(first) || !actual.AsSpan(first.Length).SequenceEqual(second))
                throw new InvalidDataException("Queued writes interleaved");
        }
        var racing = await selected.OpenReadAsync();
        using var cancellation = new CancellationTokenSource();
        byte[] target = new byte[first.Length];
        var read = racing.ReadAsync(target, cancellation.Token).AsTask();
        var cancel = Task.Run(cancellation.Cancel);
        var close = racing.DisposeAsync().AsTask();
        try { await read; } catch (OperationCanceledException) when (read.IsCanceled) {}
        Array.Fill(target, (byte)201);
        await Task.WhenAll(cancel, close);
        if (Array.Exists(target, value => value != 201)) throw new InvalidDataException("Late write to caller buffer");
    }

    internal static int Run(bool desktop = false)
    {
        var directory = Directory.CreateTempSubdirectory("Domleaf-storage-");
        string path = Path.Combine(directory.FullName, "Проверка Ω.txt");
        string second = Path.Combine(directory.FullName, "Second.txt");
        byte[] original = [0, 17, 255, 38];
        File.WriteAllBytes(path, original);
        File.WriteAllBytes(second, []);
        string title = $"Domleaf picker {Environment.ProcessId}";
        try
        {
            Stream? survivor = null;
            Stream? survivingWriter = null;
            IStorageFile? kept = null;
            Exception? failure = null;
            using (var app = new Application(new Assets()))
            {
                var owner = app.OpenWindow(new WindowOptions { Page = "probe.html" });
                app.Dispatcher.Post(async () =>
                {
                    try
                    {
                        await owner.WaitForOpenAsync();
                        try
                        {
                            await owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title + " unsupported",
                                FileTypeFilters = [new() { DisplayName = "Unregistered", MimeTypes = ["application/x-domleaf-unregistered"] }] });
                            throw new InvalidDataException("Accepted unknown MIME filter");
                        }
                        catch (DomleafException error) when (error.Code == DomleafErrorCode.UnsupportedOption) {}
                        var pending = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title + " open",
                            FileTypeFilters = [new() { DisplayName = "Text", Extensions = ["txt"] }] });
                        await Task.Run(() => Select(title + " open", path));
                        kept = (await pending).Single();
                        Console.WriteLine("Open picker returned selected item.");
                        if (kept.Name != Path.GetFileName(path) || !kept.Uri.IsFile || !kept.TryGetLocalPath(out var local) || local != path)
                            throw new InvalidDataException("Incorrect storage identity");
                        await using (var input = await kept.OpenReadAsync())
                        {
                            byte[] data = new byte[8];
                            if (input.CanSeek || input.CanWrite || !input.CanRead || await input.ReadAsync(data) != original.Length
                                || !data.AsSpan(0, original.Length).SequenceEqual(original) || input.Read(data, 0, 1) != 0)
                                throw new InvalidDataException("Native read or EOF");
                        }
                        var save = owner.Dialogs.SaveFileAsync(new FileSaveOptions { Title = title + " save",
                            SuggestedFileName = Path.GetFileName(path), ConfirmOverwrite = false });
                        await Task.Run(() => Select(title + " save", path));
                        using var selected = await save ?? throw new InvalidDataException("Expected save item");
                        if (!File.ReadAllBytes(path).SequenceEqual(original)) throw new InvalidDataException("Save picker mutated file");
                        try { using var unexpected = await selected.OpenWriteAsync(StorageWriteMode.CreateNew); throw new InvalidDataException("CreateNew replaced file"); }
                        catch (DomleafException error) when (error.Code == DomleafErrorCode.AlreadyExists && error.NativeErrorCode.HasValue) {}
                        await VerifyOrderedIo(selected);
                        await using (var output = await selected.OpenWriteAsync(StorageWriteMode.Replace))
                        {
                            await output.WriteAsync(new byte[] { 1, 2 });
                            output.Write(new byte[] { 3 }, 0, 1);
                            await output.FlushAsync();
                        }
                        await using (var output = await selected.OpenWriteAsync(StorageWriteMode.Append))
                            await output.WriteAsync(new byte[] { 4 });
                        var cancel = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title });
                        var panel = await Panel(title);
                        if (PostMessage(panel, 0x10, 0, 0) == 0 || (await cancel).Count != 0)
                            throw new InvalidDataException("User dismissal");
                        survivor = await kept.OpenReadAsync();
                        survivingWriter = await selected.OpenWriteAsync(StorageWriteMode.Append);
                        var folders = owner.Dialogs.OpenFoldersAsync(new FolderOpenOptions { Title = title + " folder" });
                        await Task.Run(() => Select(title + " folder", directory.FullName));
                        using var folder = (await folders).Single();
                        if (!folder.TryGetLocalPath(out var pickedFolder) || pickedFolder != directory.FullName)
                            throw new InvalidDataException("Wrong folder selected");
                        if (desktop)
                        {
                            var capabilities = await app.GetCapabilitiesAsync();
                            if (!capabilities.IsAvailable(PlatformCapability.OpenUri) || !capabilities.IsAvailable(PlatformCapability.OpenItem) ||
                                !capabilities.IsAvailable(PlatformCapability.RevealItem)) throw new InvalidDataException("Desktop capabilities");
                            try { await app.Desktop.OpenUriAsync(new Uri("file:///invalid")); throw new InvalidDataException("Unexpected URI scheme acceptance"); }
                            catch (DomleafException error) when (error.Code == DomleafErrorCode.Unsupported) {}
                            await VerifyUri(app);
                            var missingPath = Path.Combine(directory.FullName, "будущий файл.txt");
                            var future = owner.Dialogs.SaveFileAsync(new FileSaveOptions { Title = title + " future" });
                            await Task.Run(() => Select(title + " future", missingPath));
                            using var missing = await future ?? throw new InvalidDataException("Expected prospective file");
                            if (File.Exists(missingPath) || await app.Desktop.RevealAsync(missing) != RevealResult.ContainerOpened)
                                throw new InvalidDataException("Reveal fallback failed");
                            await app.Desktop.OpenItemAsync(folder);
                            var reveal = await app.Desktop.RevealAsync(kept);
                            if (reveal != RevealResult.SelectionRequested) throw new InvalidDataException($"Shell result {reveal}");
                        }
                        var multiple = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title + " multiple",
                            AllowMultiple = true, SuggestedStartFolder = folder });
                        await Task.Run(() => Select(title + " multiple", $"\"{path}\" \"{second}\""));
                        var selectedFiles = await multiple;
                        try
                        {
                            if (!selectedFiles.Select(f => f.Name).ToHashSet().SetEquals([Path.GetFileName(path), Path.GetFileName(second)]))
                                throw new InvalidDataException("Incorrect multi-selection");
                        }
                        finally { foreach (var item in selectedFiles) item.Dispose(); }
                        using var stop = new CancellationTokenSource();
                        var active = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title + " cancel" }, stop.Token);
                        var queued = owner.Dialogs.ShowMessageAsync(new MessageOptions { Title = title + " next", Text = "FIFO" });
                        await Panel(title + " cancel");
                        stop.Cancel();
                        try { await active; throw new InvalidDataException("Expected token cancellation"); }
                        catch (OperationCanceledException) when (active.IsCanceled) {}
                        nint message = 0;
                        for (int i = 0; i < 150 && message == 0; i++) { message = FindWindow(null, title + " next"); await Task.Delay(40); }
                        if (message == 0 || GetWindowThreadProcessId(message, out var process) == 0 || process != Environment.ProcessId ||
                            FindWindow("#32770", title + " cancel") != 0 || PostMessage(message, 0x100, 13, 1) == 0)
                            throw new InvalidDataException("Mixed dialog order or owner restoration");
                        if (await queued != MessageResult.Ok) throw new InvalidDataException("Queued message result");
                        var closing = owner.Dialogs.OpenFilesAsync(new FileOpenOptions { Title = title + " close" });
                        await Panel(title + " close");
                        var keepAlive = app.OpenWindow(new WindowOptions { Page = "probe.html" });
                        await keepAlive.WaitForOpenAsync();
                        if (!await owner.RequestCloseAsync() || !closing.IsCanceled || FindWindow("#32770", title + " close") != 0)
                            throw new InvalidDataException("Owner closed before canceling its panel");
                    }
                    catch (Exception error) { failure = error; }
                    finally { app.Quit(); }
                });
                using var timeout = new Timer(_ => app.Dispatcher.Post(app.Quit), null, 45000, Timeout.Infinite);
                app.Run();
            }
            if (failure != null) throw new InvalidDataException("Windows storage integration", failure);
            if (survivor == null || survivingWriter == null || kept == null) throw new TimeoutException("Storage GUI integration");
            try { kept.OpenReadAsync(); throw new InvalidDataException("Open after application disposal"); }
            catch (ObjectDisposedException) {}
            kept.Dispose();
            using (survivor)
            using (survivingWriter)
            {
                survivingWriter.WriteAsync(new byte[] { 5 }).AsTask().GetAwaiter().GetResult();
                survivingWriter.FlushAsync().GetAwaiter().GetResult();
                byte[] data = new byte[8];
                if (survivor.Read(data) != 5 || !data.AsSpan(0, 5).SequenceEqual(new byte[] { 1, 2, 3, 4, 5 }))
                    throw new InvalidDataException("Stream failed after application and item disposal");
            }
            Console.WriteLine("PASS real COM Unicode file/open/save, dismissal, storage modes, EOF and independent stream lifetime");
            return 0;
        }
        finally { File.Delete(second); File.Delete(path); directory.Delete(); }
    }
}
