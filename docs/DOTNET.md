# .NET applications

Domleaf supports .NET 10 on Windows x64, including NativeAOT. Start with the [packaged template](DISTRIBUTION.md#net-applications). The template is a small folder browser: edit a path, load file names on a worker thread, and display the resulting collection or an error in HTML. It uses no DI or MVVM package.

## Application and resources

```csharp
[STAThread]
static void Main()
{
    using Application application = new(new EmbeddedResourceProvider(typeof(Program).Assembly));
    application.Show(new Window("Views/MainView.html")
    {
        DataContext = new MainViewModel(application.Dispatcher),
        Title = "Folder browser",
    });
    application.Run();
}
```

Create the application on an STA thread. One application can be created per process. That thread owns windows and the message loop. `Show` opens a window, `Run` processes events until the windows close, and `Dispose` releases the native engine. Dispose on the UI thread after `Run` returns; calling `Run` recursively or disposing from `Show` or `Run` callbacks throws `InvalidOperationException`. Use `Window.Close` to close a window from an event or command. A window's `Closed` event is raised once for each opening, including when the loop terminates on a failure. Teardown closes the remaining managed windows even if a close handler throws.

The application retains the models it binds but does not dispose application-owned services or models. Dispose those explicitly when no longer needed. Stop background producers when closing if they own ongoing work or resources.

`EmbeddedResourceProvider` expects manifest names to be paths. The template includes:

```xml
<EmbeddedResource Include="Views/*.html;Views/*.css" LogicalName="Views/%(Filename)%(Extension)" />
```

A stylesheet linked as `MainView.css` resolves relative to the page. An `IResourceProvider` may supply other storage; return `false` for a missing resource. HTML and CSS remain responsible for layout and presentation; see the [markup reference](MARKUP.md).

## State, collections and commands

Mark each model whose properties are read by markup with `[BindableModel]`. Models must be top-level, non-generic classes. The generator exposes public readable instance properties and writable non-init properties. No reflection accessors are required at runtime. Raise `INotifyPropertyChanged.PropertyChanged` when state changes. Use `ObservableCollection<T>` to notify item additions/removals, and mark custom item models as bindable too. Collection mutation and model updates should occur on the UI thread.

```html
<input value="{Folder, mode=twoway}">
<button onclick="{LoadFiles()}">Load files</button>
<p>{Status}</p>
<template each="file in Files"><div>{file}</div></template>
```

An action binding resolves an `ICommand` property, not an arbitrary C# method. Domleaf calls `CanExecute` before execution. The template's model implements its single command and exposes it as `LoadFiles`; applications with several commands can use their existing command implementations. Domleaf does not require a command framework. Converters register through `Application.AddConverter`; component models register through `Application.AddComponent`.

## Background work and errors

The template captures the folder on the UI thread, enumerates files using the thread pool, then posts one action through `application.Dispatcher.Post` to replace the collection and status. It catches expected file-system errors and displays the message in `Status`. A nonexistent or inaccessible path exercises this error flow.

`Post` is thread-safe and returns `false` once the loop ends; queued work is dropped during shutdown. The template's finite directory read owns no persistent resource and may finish after the window closes; its result is then discarded. For ongoing operations, arrange cancellation in the application's own lifetime code. Never block the UI thread waiting for work that needs to dispatch back to it.

`Run` installs a synchronization context for async event/command continuations. Start such work from a command or a posted action after the loop starts. Continuations posted after shutdown are dropped, so operations that must complete during shutdown must not depend on that context.

Subscribe to `Application.ProblemReported` before `Show` for failed bindings and resource diagnostics. Route these to your application's diagnostic output or an appropriate visible error view. A missing initial page throws `FileNotFoundException`. Native call failures throw `DomleafException` with a status and message. An exception escaping a command, dispatched action or event handler ends the loop and is rethrown by `Run`; catch it at your application boundary if you can present a useful fatal error. Keep expected user errors in model state, as the template does for invalid folders.

## Build and deploy

Use the template's `dotnet publish -c Release` path from the [distribution guide](DISTRIBUTION.md#net-applications). Publish output must include the matching native DLL. The wrapper checks the native ABI before creating the engine; do not combine DLLs from incompatible packages. Models are accessed by generated code, supporting trimming and NativeAOT without runtime property reflection.