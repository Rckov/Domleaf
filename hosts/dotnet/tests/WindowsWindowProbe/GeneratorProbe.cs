using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Domleaf;
using Domleaf.Binding;
using Domleaf.Resources;
using Domleaf.Windowing;

[BindableModel]
internal sealed partial class GeneratedProbeModel : ObservableObject
{
    [ObservableProperty]
    private string m_caption = "generated";
    public int ReadOnly => 17;
    public string Initial { get; init; } = "initial";
    [Obsolete("Invalid binding target", true)]
    public string Removed => throw new InvalidOperationException();
    [RelayCommand(IncludeCancelCommand = true)]
    private async Task OnLoadAsync(CancellationToken token) => await Task.Delay(10, token);
}
internal sealed class GeneratorProbe : IResourceProvider
{
    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        content = "<html><body><p id='values'>{Caption}/{ReadOnly}/{Initial}</p><button on:click='LoadCommand'>Load</button><button on:click='LoadCancelCommand'>Cancel</button></body></html>"u8.ToArray();
        return path == "generator.html";
    }
    internal static int Run()
    {
        using var app = new Application(new GeneratorProbe());
        var model = new GeneratedProbeModel();
        var window = app.OpenWindow(new WindowOptions { Page = "generator.html", DataContext = model });
        List<string> diagnostics = [];
        app.DiagnosticReported += (_, diagnostic) => diagnostics.Add(diagnostic.ToString());
        Exception? failure = null;
        app.Dispatcher.Post(async () =>
        {
            try
            {
                await window.WaitForOpenAsync();
                model.Caption = "updated";
                if (await window.UpdateDomAsync(doc => doc.QuerySelector("#values")!.Text) != "updated/17/initial")
                    throw new InvalidDataException("Generated bindings or Toolkit notification");
            }
            catch (Exception error) { failure = error; }
            finally { app.Quit(); }
        });
        app.Run();
        if (failure != null) throw failure;
        if (diagnostics.Count != 0) throw new InvalidDataException(string.Join(Environment.NewLine, diagnostics));
        Console.WriteLine("PASS AOT Toolkit field, commands, readonly/init and observable property update");
        return 0;
    }
}
