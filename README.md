![Domleaf](docs/assets/domleaf-header.png)

**Desktop interfaces with HTML and CSS, without a WebView.**

Domleaf renders HTML and CSS in a desktop window. Bind text and input fields to model properties and connect user actions to commands in your application. Domleaf provides bindings for .NET and C++.

## Features

- Bind text and attributes to model properties. Text fields, checkboxes and selection controls can write changes back to the model.
- Connect clicks, input and focus events to application commands. The application determines when each command is available.
- Use templates to repeat content for a collection or show it conditionally. Virtualization is available for lists with fixed-height rows.
- Build views with reusable components and controls such as lists, combo boxes, trees, tabs and menus. Style them with CSS.

## Markup example

This view renders one row per item in `Processes`. Right-click a row and choose **End process** to pass that row's process to the application's `StopProcess` command.

```html
<section class="processes">
    <h2>Processes</h2>
    <label for="process-query">Search</label>
    <input id="process-query" type="text" value="{Query, mode=twoway}">

    <template each="process in Processes">
        <div class="process-row" context-menu="process-actions">
            <span>{process.Name}</span>
            <span>{process.Memory}</span>
        </div>
    </template>

    <context-menu id="process-actions">
        <menu-item onclick="{StopProcess(target)}">End process</menu-item>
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

A C++ Task Manager demo is available in [GitHub Releases](https://github.com/Rckov/Domleaf/releases).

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

The starter is a folder browser: edit the path, load files on a worker thread, select a result with the mouse or arrow keys, and reload another folder. File-system errors appear in its status text. `Program.cs` creates one STA-thread `Application`, registers the results component, opens a `Window`, and calls `Run`. Dispose the application on that thread after the loop ends. The application retains bound models but does not dispose application-owned models or services.

Mark models with `[BindableModel]`, raise `INotifyPropertyChanged` for changed properties, and use `ObservableCollection<T>` for changing lists. Custom item models also need `[BindableModel]`. Models must be top-level, non-generic, non-static classes and cannot be file-local. Bindings read public instance properties; two-way bindings require a public non-init setter. An `onclick` binding resolves an `ICommand` property, not a C# method. The starter exposes its single command as `LoadFiles`; existing command libraries can be used without a required MVVM dependency.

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

CMake FetchContent downloads the versioned SDK with a pinned SHA-256 and compiles the C++ wrapper. The native DLL is ready-built; Rust and a Domleaf checkout are not required. The application links `Domleaf::Cpp`. See [SDK distribution](docs/DISTRIBUTION.md) for prerequisites, Debug builds and release preparation.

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

- [Markup, bindings and controls](docs/MARKUP.md)
- [SDK distribution and releases](docs/DISTRIBUTION.md)
- [C++ bindings](hosts/cpp)
- [.NET applications](#net)
- [C API](native/include/domleaf.h)

Report bugs and request features in [GitHub Issues](https://github.com/Rckov/Domleaf/issues).

## License

Domleaf is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for third-party dependencies.