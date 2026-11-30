using Domleaf;
using Domleaf.Binding;
using Domleaf.Desktop;
using Domleaf.Dom;
using Domleaf.Diagnostics;
using Domleaf.Resources;
using Domleaf.Windowing;

[BindableModel]
internal sealed class ProbeModel
{
    internal static readonly FormatException GetterError = new("getter origin");
    public string Broken => throw GetterError;
    public string Caption => "Текст Ω";
    internal TaskCompletionSource Input { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
    public Action HiddenAction => () => Input.TrySetException(new InvalidOperationException("Hidden command ran"));
    public Action Activate => () => Input.TrySetResult();
}

internal sealed class Assets : IResourceProvider
{
    internal static readonly IOException ResourceError = new("resource origin");
    public int Calls { get; private set; }
    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        Calls++;
        content = "<html><body><p id='caption'>{Caption}</p></body></html>"u8.ToArray();
        if (path == "independent.html")
        {
            content = "<html><body><button id='first'>A</button><button hidden on:click='HiddenAction'>Hidden</button><button id='independent' on:click='Activate'>Independent</button></body></html>"u8.ToArray();
            return true;
        }
        if (path == "bad-resource") throw ResourceError;
        if (path == "diagnostics.html")
        {
            content = "<html><body><p>{Broken}</p><p>{Caption | fail}</p></body></html>"u8.ToArray();
            return true;
        }
        return path == "probe.html";
    }
}

internal static class Program
{
    private static void Check(bool value, string message)
    {
        if (!value) throw new InvalidOperationException(message);
    }

    [STAThread]
    private static int Main(string[] args)
    {
        if (args is ["clipboard-read"]) return ClipboardProbe.Verify(write: false);
        if (args is ["clipboard-private-child", var station]) return ClipboardProbe.Child(station);
        if (args is ["clipboard-private"]) return ClipboardProbe.Run();
        if (args is ["clipboard-private-cpp"]) return ClipboardProbe.Run(cpp: true);
        if (args is ["picker"]) return PickerProbe.Run();
        if (args is ["picker-force"]) return PickerProbe.ForceStop();
        if (args is ["preferences"] && OperatingSystem.IsWindows()) return PreferenceProbe.Run();
        if (args is ["desktop"]) return PickerProbe.Run(desktop: true);
        if (args is ["generator"]) return GeneratorProbe.Run();
        if (args is ["message"]) return MessageProbe.Run();
        if (args is ["diagnostics"]) return VerifyDiagnostics();
        if (args.Length == 1) return VerifyForceStop(args[0]);
        var assets = new Assets();
        using var app = new Application(assets);
        var owner = app.OpenWindow(new WindowOptions { Page = "probe.html", DataContext = new ProbeModel() });
        var early = app.OpenWindow(new WindowOptions { Page = "probe.html" });
        bool unexpectedEvent = false;
        early.Opened += (_, _) => unexpectedEvent = true;
        early.Closed += (_, _) => unexpectedEvent = true;
        var earlyOpen = early.WaitForOpenAsync();
        var earlyClose = early.RequestCloseAsync();
        var missing = app.OpenWindow(new WindowOptions { Page = "missing" });
        missing.Closed += (_, _) => unexpectedEvent = true;
        var missingOpen = missing.WaitForOpenAsync();
        var canceledWaiter = owner.WaitForOpenAsync(new CancellationToken(true));
        var ownerWait = Task.Run(() => owner.WaitForOpenAsync());
        Check(assets.Calls == 0 && owner.ClientSize == null && owner.State == null, "Premature page load or snapshot");
        owner.Resize(new Size(600, 400));
        owner.Title = "Domleaf window contract";
        Task<bool>? exit = null;
        Task<bool>? joinedExit = null;
        Exception? failure = null;
        app.Dispatcher.Post(async () =>
        {
            try
            {
                await ownerWait;
                Check(owner.Lifecycle == WindowLifecycle.Open && owner.ClientSize == new Size(600, 400), "Initial size");
                Check(canceledWaiter.IsCanceled && await earlyClose && earlyOpen.IsCanceled, "Independent opening waiter or early close");
                try { await missingOpen; throw new InvalidDataException("Missing page opened"); }
                catch (DomleafException error) when (error.Message.Contains("missing")) {}
                Check(!unexpectedEvent && missing.Lifecycle == WindowLifecycle.Failed, "Unexpected window event");
                await VerifyDom(owner);
                var snapshot = await app.GetCapabilitiesAsync();
                Check(snapshot.IsAvailable(PlatformCapability.ClipboardText), "Missing capability");
                TaskCompletionSource resized = new(TaskCreationOptions.RunContinuationsAsynchronously);
                owner.SizeChanged += (_, change) =>
                {
                    if (change.Current == new Size(700, 500)) resized.TrySetResult();
                };
                owner.Title = "Domleaf resized";
                owner.Resize(new Size(700, 500));
                await resized.Task;
                var child = app.OpenWindow(new WindowOptions { Page = "probe.html", Owner = owner });
                await child.WaitForOpenAsync();
                int decisions = 0;
                bool veto = true;
                Task<int>? abandonedDom = null;
                List<ulong> closed = [];
                owner.Closed += (_, _) => closed.Add(owner.Id);
                child.Closed += (_, _) => closed.Add(child.Id);
                ClosingEventArgs? decision = null;
                child.Closing += async (_, args) =>
                {
                    decisions++;
                    if (!veto)
                    {
                        var commit = args.GetDeferral();
                        app.Dispatcher.Post(() =>
                        {
                            commit.Complete();
                            abandonedDom = child.UpdateDomAsync(_ => 123);
                        });
                        return;
                    }
                    decision = args;
                    var deferral = args.GetDeferral();
                    await Task.Yield();
                    args.Cancel = true;
                    args.Cancel = false;
                    await Task.Run(() => { deferral.Complete(); deferral.Dispose(); });
                };
                var attempt = owner.RequestCloseAsync();
                var joined = owner.RequestCloseAsync();
                var pendingOnVeto = app.OpenWindow(new WindowOptions { Owner = owner, Page = "probe.html" });
                var deferredOpening = pendingOnVeto.WaitForOpenAsync();
                Check(!await attempt && !await joined && closed.Count == 0 && decisions == 1, "Subtree veto or join");
                await deferredOpening;
                Check(owner.IsOpen && child.IsOpen && pendingOnVeto.IsOpen, "Subtree did not roll back");
                try { decision!.Cancel = true; throw new InvalidDataException("Late cancel accepted"); }
                catch (InvalidOperationException) {}
                Check(!await app.RequestExitAsync() && child.IsOpen && owner.IsOpen, "Graceful exit veto");
                veto = false;
                var independent = app.OpenWindow(new WindowOptions { Page = "probe.html" });
                await independent.WaitForOpenAsync();
                var committing = owner.RequestCloseAsync();
                var pendingOnCommit = app.OpenWindow(new WindowOptions { Owner = owner, Page = "probe.html" });
                var canceledOpening = pendingOnCommit.WaitForOpenAsync();
                pendingOnCommit.Opened += (_, _) => unexpectedEvent = true;
                pendingOnCommit.Closed += (_, _) => unexpectedEvent = true;
                Check(await committing && closed.SequenceEqual(new[] { child.Id, owner.Id }), "Subtree commit order");
                Check(canceledOpening.IsCanceled && !unexpectedEvent && pendingOnCommit.Lifecycle == WindowLifecycle.Closed, "Pending creation survived commit");
                try { await abandonedDom!; throw new InvalidDataException("DOM work outlived owner commit"); }
                catch (DomleafOperationCanceledException error) when (error.Reason == CancellationReason.OwnerClosed) {}
                exit = app.RequestExitAsync();
                joinedExit = app.RequestExitAsync();
            }
            catch (Exception error) { failure = error; app.Quit(); }
        });
        using var timeout = new Timer(_ => app.Dispatcher.Post(app.Quit), null, 30000, Timeout.Infinite);
        app.Run();
        if (failure != null) throw new InvalidDataException("GUI scenario failed", failure);
        Check(exit?.IsCompletedSuccessfully == true && exit.Result && joinedExit?.IsCompletedSuccessfully == true && joinedExit.Result, "Graceful exit or timeout");
        Console.WriteLine("PASS window creation, native snapshots, DOM, subtree close, joined exit");
        return 0;
    }

    private static int VerifyDiagnostics()
    {
        using var app = new Application(new Assets());
        List<DomleafDiagnostic> records = [];
        app.DiagnosticReported += (_, record) => records.Add(record);
        var converter = new FormatException("converter origin");
        app.AddConverter("fail", _ => throw converter);
        var bad = app.OpenWindow(new WindowOptions { Page = "bad-resource" });
        var failure = bad.WaitForOpenAsync();
        var bound = app.OpenWindow(new WindowOptions { Page = "diagnostics.html", DataContext = new ProbeModel() });
        bound.Opened += (_, _) => app.Dispatcher.Post(app.Quit);
        app.Run();
        Check(failure.IsFaulted, "Missing resource operation error");
        Check(records.Exists(d => d.Code == DiagnosticCode.ResourceFailed && d.OriginalException == Assets.ResourceError), "Resource exception");
        Check(records.Exists(d => d.Code == DiagnosticCode.BindingReadFailed && d.PropertyPath == "Broken" && d.OriginalException == ProbeModel.GetterError), "Getter exception");
        Check(records.Exists(d => d.Code == DiagnosticCode.ConversionFailed && d.OriginalException == converter), "Converter exception");
        Check(records.Exists(d => d.WindowId == bound.Id && d.ResourceUri != null && d.BindingExpression != null), "Native binding context");
        Console.WriteLine("PASS typed resource, getter and converter diagnostics with original exceptions");
        return 0;
    }

    private static int VerifyForceStop(string mode)
    {
        var assets = new Assets();
        using var app = new Application(assets);
        var window = app.OpenWindow(new WindowOptions { Page = "probe.html" });
        var wait = window.WaitForOpenAsync();
        if (mode is "before-run" or "before-dispose")
        {
            var work = window.UpdateDomAsync(_ => 1);
            if (mode == "before-dispose") app.Dispose();
            else { app.Quit(); app.Run(); }
            Check(wait.IsCanceled && work.IsCanceled && assets.Calls == 0 && window.Lifecycle == WindowLifecycle.Closed, "Quit before Run");
        }
        else if (mode == "pending-decision")
        {
            CloseDeferral? retained = null;
            Task<bool>? close = null, exit = null;
            window.Closing += (_, args) =>
            {
                retained = args.GetDeferral();
                app.Dispatcher.Post(app.Quit);
            };
            window.Opened += (_, _) => { close = window.RequestCloseAsync(); exit = app.RequestExitAsync(); };
            app.Run();
            Check(retained != null && close?.IsCanceled == true && exit?.IsCanceled == true, "Forced close and exit results");
            Task.Run(retained!.Complete).GetAwaiter().GetResult();
        }
        else throw new ArgumentException("Unknown force-stop scenario", nameof(mode));
        try { window.RequestCloseAsync(); throw new InvalidDataException("Accepted close after Stopping"); }
        catch (InvalidOperationException) {}
        try { app.RequestExitAsync(); throw new InvalidDataException("Accepted exit after Stopping"); }
        catch (InvalidOperationException) {}
        try { window.WaitForOpenAsync(); throw new InvalidDataException("Returned cached open after Stopping"); }
        catch (InvalidOperationException) {}
        Console.WriteLine($"PASS {mode}");
        return 0;
    }

    private static async Task VerifyDom(Window owner)
    {
        Document? expired = null;
        string? caption = await owner.UpdateDomAsync(doc =>
        {
            expired = doc;
            Task.Run(() =>
            {
                try { doc.QuerySelector("#caption"); }
                catch (InvalidOperationException) { return; }
                throw new InvalidDataException("Cross-thread document access succeeded");
            }).GetAwaiter().GetResult();
            return doc.QuerySelector("#caption")?.Text;
        });
        Check(caption == "Текст Ω", "Generated model binding or DOM result");
        try { expired!.QuerySelector("#caption"); throw new InvalidDataException("Expired document access succeeded"); }
        catch (InvalidOperationException) {}
        var expected = new FormatException("callback exception");
        try { await owner.UpdateDomAsync<int>(_ => throw expected); throw new InvalidDataException("Callback error lost"); }
        catch (FormatException actual) when (ReferenceEquals(actual, expected)) {}
    }
}
