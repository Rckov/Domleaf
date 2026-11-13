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

### .NET

The .NET template is available as [Domleaf.Templates](https://www.nuget.org/packages/Domleaf.Templates).

```sh
dotnet new install Domleaf.Templates
dotnet new domleaf-app -n MyApp
```

### C++

Install [Domleaf C++ Templates](https://marketplace.visualstudio.com/items?itemName=Rckov.domleaf-cpp-templates) from Visual Studio Marketplace. In Visual Studio 2026, choose **Create a new project** and select **Domleaf C++ App**.

Build and run for x64. The template installs the prebuilt [Domleaf.Cpp](https://www.nuget.org/packages/Domleaf.Cpp) package when you create the project.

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
- [C++ bindings](hosts/cpp)
- [.NET bindings](hosts/dotnet/src/Domleaf)
- [C API](native/include/domleaf.h)

Report bugs and request features in [GitHub Issues](https://github.com/Rckov/Domleaf/issues).

## License

Domleaf is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for third-party dependencies.
