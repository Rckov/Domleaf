using System.Runtime.InteropServices;
using Domleaf;
using Domleaf.Dialogs;
using Domleaf.Windowing;

internal static partial class MessageProbe
{
    [LibraryImport("user32.dll", EntryPoint = "FindWindowW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint FindWindow(string? className, string title);
    [LibraryImport("user32.dll")]
    private static partial uint GetWindowThreadProcessId(nint window, out uint process);
    [LibraryImport("user32.dll")]
    private static partial int IsWindowEnabled(nint window);
    [LibraryImport("user32.dll", EntryPoint = "PostMessageW")]
    private static partial int PostMessage(nint window, uint message, nuint key, nint info);

    private static string Title(string name) => $"Domleaf contract {Environment.ProcessId} {name}";
    private static nint OwnWindow(string name)
    {
        var hwnd = FindWindow(null, Title(name));
        if (hwnd != 0 && (GetWindowThreadProcessId(hwnd, out var process) == 0 || process != Environment.ProcessId))
            throw new InvalidOperationException("Unexpected window process");
        return hwnd;
    }

    private static async Task<nint> WaitWindow(string name)
    {
        for (int i = 0; i < 100; ++i)
        {
            var hwnd = OwnWindow(name);
            if (hwnd != 0) return hwnd;
            await Task.Delay(40);
        }
        throw new TimeoutException(name);
    }

    private static void Key(nint hwnd, nuint key)
    {
        if (PostMessage(hwnd, 0x100, key, 1) == 0 || PostMessage(hwnd, 0x101, key, unchecked((int)0xc0000001)) == 0)
            throw new InvalidOperationException("Window did not accept test key.");
    }

    internal static int Run()
    {
        using var app = new Application(new Assets());
        var owner = app.OpenWindow(new WindowOptions { Page = "probe.html", Title = Title("owner") });
        var model = new ProbeModel();
        var other = app.OpenWindow(new WindowOptions { Page = "independent.html", DataContext = model, Title = Title("other") });
        bool done = false;
        Exception? failure = null;
        app.Dispatcher.Post(async () =>
        {
            try
            {
                await owner.WaitForOpenAsync();
                await other.WaitForOpenAsync();
                owner.Title = Title("renamed owner");
                await WaitWindow("renamed owner");
                var options = new MessageOptions { Title = Title("first"), Text = "<strong>Literal Ω</strong>", Buttons = MessageButtons.YesNo };
                var first = owner.Dialogs.ShowMessageAsync(options);
                using var token = new CancellationTokenSource();
                var skipped = owner.Dialogs.ShowMessageAsync(new MessageOptions { Title = Title("skipped"), Text = "Queued" }, token.Token);
                var second = owner.Dialogs.ShowMessageAsync(new MessageOptions { Title = Title("second"), Text = "Second", Buttons = MessageButtons.OkCancel });
                token.Cancel();
                var panel = await WaitWindow("first");
                if (IsWindowEnabled(OwnWindow("renamed owner")) != 0 || IsWindowEnabled(OwnWindow("other")) == 0 || OwnWindow("second") != 0)
                    throw new InvalidOperationException("Incorrect owner modality or FIFO");
                await other.UpdateDomAsync(doc => doc.QuerySelector("#first")!.Focus());
                Key(OwnWindow("other"), 9);
                Key(OwnWindow("other"), 13);
                await model.Input.Task.WaitAsync(TimeSpan.FromSeconds(3));
                Key(panel, 27);
                if (PostMessage(panel, 0x10, 0, 0) == 0) throw new InvalidOperationException("Close message failed.");
                await Task.Delay(120);
                if (first.IsCompleted || OwnWindow("first") == 0) throw new InvalidOperationException("Unsafe implicit selection");
                Key(panel, 13);
                if (await first != MessageResult.No || !skipped.IsCanceled || OwnWindow("skipped") != 0)
                    throw new InvalidOperationException("Default or canceled queued dialog");
                panel = await WaitWindow("second");
                Key(panel, 27);
                if (await second != MessageResult.Cancel || IsWindowEnabled(OwnWindow("renamed owner")) == 0)
                    throw new InvalidOperationException("Escape or owner restoration");
                bool confirm = true;
                owner.Closing += async (_, decision) =>
                {
                    if (!confirm) return;
                    using var deferral = decision.GetDeferral();
                    var answer = await owner.Dialogs.ShowMessageAsync(new MessageOptions {
                        Title = Title("confirmation"), Text = "Close window?", Buttons = MessageButtons.YesNo
                    });
                    decision.Cancel = answer == MessageResult.No;
                };
                var attempted = owner.RequestCloseAsync();
                panel = await WaitWindow("confirmation");
                if (owner.Lifecycle != WindowLifecycle.ClosePending) throw new InvalidOperationException("Confirmation lost its owner");
                try
                {
                    app.OpenWindow(new WindowOptions { Owner = owner, Page = "probe.html" });
                    throw new InvalidDataException("ClosePending accepted a new application child.");
                }
                catch (InvalidOperationException) {}
                Key(panel, 13);
                if (await attempted || !owner.IsOpen) throw new InvalidOperationException("Confirmation veto was lost");
                confirm = false;
                var abandoned = owner.Dialogs.ShowMessageAsync(options);
                await WaitWindow("first");
                if (!await owner.RequestCloseAsync()) throw new InvalidOperationException("Close veto");
                try { await abandoned; throw new InvalidDataException("Message survived owner"); }
                catch (DomleafOperationCanceledException error) when (error.Reason == CancellationReason.OwnerClosed) {}
                done = true;
            }
            catch (Exception error) { failure = error; }
            finally { app.Quit(); }
        });
        using var timeout = new Timer(_ => app.Dispatcher.Post(app.Quit), null, 30000, Timeout.Infinite);
        app.Run();
        if (failure != null) throw new InvalidDataException("Message GUI integration", failure);
        if (!done) throw new TimeoutException("Message GUI integration");
        Console.WriteLine("PASS real message modal, default, Escape, close, FIFO, owner and independent window");
        return 0;
    }
}
