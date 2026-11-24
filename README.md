![Domleaf](docs/assets/domleaf-header.png)

**Desktop interfaces with HTML and CSS, without a WebView.**

Domleaf renders HTML and CSS in a desktop window. Bind text and input fields to model properties and connect user actions to commands in your application. Domleaf provides bindings for .NET and C++.

## Features

- Bind text and attributes to model properties. Text fields, checkboxes and selection controls can write changes back to the model.
- Connect keyboard, pointer, input and focus events to application commands. Read event details and cancel default actions when needed.
- Query and update the DOM, focus elements and control scrolling from a scoped application callback.
- Use templates to repeat content for a collection or show it conditionally. Virtualization is available for lists with fixed-height rows.
- Build views with reusable components, reactive inputs and controls such as lists, combo boxes, trees, tabs and menus. Style them with CSS.

## Markup example

This view renders one row per item in `Processes`. Right-click a row and choose **End process** to pass that row's process to the application's `StopProcess` command.

```html
<section class="processes">
    <h2>Processes</h2>
    <label for="process-query">Search</label>
    <input id="process-query" type="text" bind:value="Query">

    <template each="process in Processes">
        <div class="process-row" context-menu="process-actions">
            <span>{process.Name}</span>
            <span>{process.Memory}</span>
        </div>
    </template>

    <context-menu id="process-actions">
        <menu-item on:click="StopProcess(target)">End process</menu-item>
    </context-menu>
</section>
```

Typing in the search field updates `Query`. The application decides how to filter the collection and what to do when `StopProcess` runs.

```css
.process-row {
    display: flex;
    justify-content: space-between;
    padding: 10px 14px;
}
```

## Getting started

### .NET

The .NET template is available as [Domleaf.Templates](https://www.nuget.org/packages/Domleaf.Templates).

```sh
dotnet new install Domleaf.Templates
dotnet new domleaf-app -n MyApp
cd MyApp
dotnet run
dotnet publish -c Release
```

Use .NET 10 on Windows x64. The template references the `Domleaf` NuGet package, which supplies the model generator and matching native DLL; no Rust checkout is needed. Release publication uses NativeAOT and requires the .NET native build prerequisites (Visual Studio C++ desktop tools and a Windows SDK). Deploy the complete publish directory, including `domleafnative.dll`.

The starter is a folder browser: edit the path, load files on a worker thread, select a result with the mouse or arrow keys, and reload another folder. File-system errors appear in its status text. `Program.cs` creates one STA-thread `Application`, registers the results component, opens a `Window`, and calls `Run`. A page without a model needs only:

```csharp
internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using Domleaf.Application app = new();
        app.Show(new Domleaf.Window("Views/MainView.html"));
        app.Run();
    }
}
```

The default application reads embedded resources from the managed entry assembly, including in NativeAOT builds. It does not depend on the current directory or the assembly containing a helper that constructs it. For resources in another assembly, pass `new EmbeddedResourceProvider(typeof(ViewMarker).Assembly)` to the constructor; for files, generated content or combined sources, pass an `IResourceProvider`. An unmanaged host without a managed entry assembly must supply a provider explicitly.

Create only one application per process and dispose it on its UI thread after the loop ends. `Window` options and `DataContext` are set before `Show`; multiple windows can share the application. `Window.Close()` closes an individual window, while `Application.Quit()` requests that the loop end and closes all remaining windows. Call both on the UI thread, or use `application.Dispatcher.Post` from a worker. `Quit` does not interrupt the current callback or replace disposal. The application retains bound models but does not dispose application-owned models or services.

Mark models with `[BindableModel]`, raise `INotifyPropertyChanged` for changed properties, and use `ObservableCollection<T>` for changing lists. Custom item models also need `[BindableModel]`. Models must be top-level, non-generic, non-static classes and cannot be file-local. Bindings read public instance properties. Two-way bindings require a public non-init setter. The generator skips properties and getters marked `[Obsolete(..., true)]`. Marking only the setter this way keeps the binding readable. An event binding resolves an `ICommand`, `Action`, `Action<object?>` or `Action<DomEvent>` property. A synchronous method can be exposed as a method-group property, such as `public Action Quit => application.Quit`. The starter keeps `ICommand` for its `LoadFiles` availability check; existing command libraries can be used without a required MVVM dependency. See [actions in application code](docs/MARKUP.md#actions-in-application-code) for both languages.

HTML and CSS are embedded with path names such as `Views/MainView.html`. The template includes the flat `Views/*.html` and `Views/*.css` files automatically; adjust the project resource items when adding other directories or assets. Relative links resolve from the page URI. `MainView.html` loads `FolderResults.html`, and `AddComponent("folder-results", _ => model)` explicitly gives that component the shared model. See the [markup reference](docs/MARKUP.md) for expressions, writable bindings, controls and component contexts.

Update models and collections on the UI thread. The starter captures the folder before starting work, catches expected file-system failures, then uses `application.Dispatcher.Post` to apply results. `Post` returns `false` after shutdown; queued work is discarded. Stop ongoing producers when closing and never block the UI thread waiting for work that needs to post back. The starter's finite directory read can finish after the window closes and discard its result.

Subscribe to `Application.ProblemReported` before `Show` for binding and resource failures. The starter sends these to `Trace` (visible in a debugger or configured trace listener); expected user errors belong in model state. A missing initial page throws `FileNotFoundException`. An exception escaping a command, posted action or event handler ends the loop and is rethrown by `Run`.

### C++

Download `domleaf-cpp-template-<version>.zip` from the matching [GitHub release](https://github.com/Rckov/Domleaf/releases). Extract it and open the folder in Visual Studio with C++ and CMake tools installed. Or use an x64 Native Tools shell:

```powershell
cmake --preset release
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

CMake FetchContent downloads the versioned SDK with a pinned SHA-256 and compiles the C++ wrapper. The native DLL is ready-built; Rust and a Domleaf checkout are not required. The application links `Domleaf::Cpp`. See the [C++ starter instructions](templates/cpp-app/README.md) for prerequisites and Debug builds.

The default application loads `RCDATA` resources from the executable. Add a page and its stylesheet to the application's `.rc` file using their paths as resource identifiers:

```rc
Views/MainView.html RCDATA "Views/MainView.html"
Views/MainView.css RCDATA "Views/MainView.css"
```

```cpp
#include <domleaf/application.hpp>

int main() {
    domleaf::Application app;
    app.show("memory:/Views/MainView.html");
    app.run();
}
```

No Win32 loading code or URI-to-resource table is needed. Resource identifiers follow Win32 naming rules: leave them unquoted, use uppercase for non-ASCII letters, and avoid spaces in identifiers. URI paths are UTF-8 and may be percent-encoded; query strings and fragments do not form part of the resource name. Relative links resolve from the page URI. The current directory is irrelevant to embedded resources.

To use another source, pass a `ResourceLoader` to `Application`. The loader receives the URI unchanged and fully replaces the default; it can call `domleaf::load_embedded_resource(uri)` to combine executable resources with generated content. A custom loader can read resources from a DLL, archive or file system. Supply a model and `WindowOptions` to `show` when needed; converters and components require registration only when used. `Application` owns the message loop and initializes COM, `WindowId` identifies each window, and `close`/`quit` request individual/application shutdown. Call application methods on its creating thread; `post` accepts work from any thread. Stop and join producers before destroying the application.

For C++ models derived from `PropertyModel`, `bind_command("Save", callback, predicate)` creates and registers a command together; the predicate is optional. HTML can bind `on:click` or `on:dblclick` to it. Selection controls also deliver `on:input` after the user's choice writes the model. The [markup reference](docs/MARKUP.md) describes scopes, supported events and the engine features that are not exposed through the host bindings.

## Building from source

From a Windows x64 checkout, run `cargo xtask build` to build the native engine and both host libraries in Release. To build selected parts, pass their names, for example `cargo xtask build dotnet cpp`. Run `cargo xtask test` for the Rust workspace tests.

## Language support

- [x] .NET 10
- [x] C++
- [ ] Python
- [ ] Java
- [ ] Rust

## Platforms

- [x] Windows x64
- [ ] Linux
- [ ] macOS

> [!WARNING]
> Domleaf is still in development. See the [markup reference](docs/MARKUP.md#limits) for rendering limits.

## Documentation

- [Interactive desktop handbook](docs/handbook)
- [Markup, bindings and controls](docs/MARKUP.md)
- [C++ starter setup](templates/cpp-app/README.md)
- [SDK release workflow](.github/workflows/release.yml)
- [C++ bindings](hosts/cpp)
- [.NET applications](#net)
- [C API](native/include/domleaf.h)

To open the handbook from the repository root, build the engine with `cargo xtask build engine`, then run `dotnet run --project docs/handbook/Handbook.csproj -c Release`.

To run a handbook example in C++, use these commands from the same directory:

```powershell
cmake -S docs/handbook/Native -B artifacts/handbook/native -A x64
cmake --build artifacts/handbook/native --config Release
.\artifacts\handbook\native\Release\HandbookExample.exe Moire
```

Report bugs and request features in [GitHub Issues](https://github.com/Rckov/Domleaf/issues).

## License

Domleaf is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for third-party dependencies.