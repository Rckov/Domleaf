![Domleaf](docs/assets/domleaf-header.png)

**Desktop interfaces with HTML and CSS, without a WebView.**

Domleaf is a UI framework for desktop applications. Write views in HTML and CSS, then bind them to properties and commands in your application. Domleaf renders the views in a native window and updates them when the application reports a change.

## Features

- Bind text and attributes to model properties. Text fields, checkboxes and selection controls can write changes back to the model.
- Connect clicks, input and focus events to application commands. The application determines when each command is available.
- Use templates to repeat content for a collection or show it conditionally. Virtualization is available for lists with fixed-height rows.
- Build views with reusable components and controls such as lists, combo boxes, trees, tabs and menus. Style them with CSS.

## Markup example

This view renders one row per item in `Processes`. Right-click a row and choose **End process** to pass that row's process to the application's `StopProcess` command.

```html
<section>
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

## Task Manager sample

The [Task Manager sample](samples/dotnet-taskmgr) shows how views, styles and application code fit together. Its [controls page](samples/dotnet-taskmgr/Views/TestsView.html) demonstrates menus, tabs, trees and selection controls. The [page model](samples/dotnet-taskmgr/ViewModels/TestsViewModel.cs) supplies their data and commands. The sample uses the .NET bindings.

## Project status

Domleaf is in development and currently targets Windows x64. It implements a subset of HTML and CSS for desktop interfaces. See the [markup reference](docs/MARKUP.md#limits) for rendering limits.

## Documentation

- [Markup, bindings and controls](docs/MARKUP.md)
- [.NET bindings](hosts/dotnet/src/Domleaf)
- [C API](native/include/domleaf.h)

Report bugs and request features in [GitHub Issues](https://github.com/Rckov/Domleaf/issues).

## License

Domleaf is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for third-party dependencies.