# Markup

Domleaf shows HTML pages in native windows and binds them to the objects of an application. An example application is in [`samples/dotnet-taskmgr`](../samples/dotnet-taskmgr).

## Placeholders

- `{Name}` shows a property of the model in text or in an attribute value.
- `{Order.Customer.Name}` reads a nested property. If an object on the path is null, the result is null.
- `{'text'}`, `{42}`, `{true}`, `{false}`, and `{null}` are literal values.
- `{!Ready}` negates a value.
- `{Count == 0}` and `{Count != 0}` compare two values.
- `{Ready && Visible}` and `{Ready || Forced}` combine conditions.
- `{Ready ? 'Yes' : 'No'}` picks one of two values.
- `{Size | bytes}` passes the value through the converter named `bytes`.
- Null shows as nothing; boolean values show as `true` or `false`.
- An object shows as its display text, `ToString` in .NET.
- Two objects are equal when they are the same object or the application says they are equal.
- An object equals a text when its display text matches, so `{State == 'Running'}` works for an enum.
- Text inside `<style>` and `<script>` is not read for placeholders.

## Attributes

- `hidden="{!Expanded}"` is present only while the value is true. The same works for `checked`, `disabled`, `selected`, `readonly`, and `multiple`.
- `value="{Query, mode=twoway}"` writes what the user types back to the property.
- `checked="{Enabled, mode=twoway}"` on a checkbox shows the property and writes the user's choice back.
- `onclick="{Save}"` runs a command on click if the command allows it.
- `onclick="{Remove(item)}"` runs a command with an argument.
- A click goes to the nearest element with `onclick`, starting from the clicked one.
- `oninput`, `onfocus`, and `onblur` run a command on input, focus, and loss of focus.
- On input, two-way bindings write the model before `oninput` runs, regardless of attribute order. A failed write reports a problem and the command still runs with the model's current value.
- A two-way binding must name a property. Within `each`, use `item.Property`; assigning the scope variable `item` itself reports a problem.
- `data-window-drag` lets the user drag the window by the element. A double click on it maximizes or restores the window.
- `data-window-action="minimize"`, `"maximize"`, or `"close"` does that to the window on click.

## Templates

- `<template each="item in Items">` repeats its content for every item.
- Rows are reused by position. A row that gets a different item updates in place.
- `virtualize item-height="40"` on an `each` template creates only the rows near the visible area. The template must hold one element, and every row must be `item-height` CSS pixels tall.
- `<template if="{Condition}">` shows its content only while the condition is true.
- A template takes either `each` or `if`, not both.

## Controls

- `<list-box value="{Current, mode=twoway}">` shows the current selection and writes the user's choice back to `Current`.
- A `<list-item>` made by `each` writes the object from that row. Other list items use their `value` attribute or, if they have none, their text.
- Up, Down, Home, and End move the selection when the list box has focus.
- `<combo-box>` shows its own content. A click, Enter, Space, F4, or Alt+Down opens the `<list-box>` inside it. Up and Down change the selection while the list is closed.
- A `<menu-bar>` contains `<menu-item>` elements. Put a `<menu-list>` inside a menu item to add a submenu. Use `<hr>` to separate items.
- Click an item with an `onclick` command or press Enter while it is highlighted to run the command and close the menu. Arrow keys move through the open menu. Escape closes one level.
- `<context-menu id="rows">` opens at the pointer when the user right-clicks an element with `context-menu="rows"`. Inside that menu, `target` is the item from the clicked `each` row.
- When a menu opens, Domleaf sets `aria-disabled="true"` on items whose commands cannot run. Clicking one of these items or an item with `disabled` does nothing.
- `<tree-view>` with `<template each="node in Roots" children="node.Children">` shows a tree. Bind `value` to the selected node as in a list box.
- Each `<tree-item>` has `aria-level`. Rows with children also have `aria-expanded`. Click the `<tree-toggle>` or double-click the row to expand or collapse it. Right expands a branch and Left collapses it.
- Put one `<tab-list>` followed by its `<tab-panel>` elements directly inside `<tab-control>`. Add one `<tab-item>` to the list for each panel. Give the item and panel the same nonempty `value` and use a different value for each pair.
- `<tab-control value="{Section, mode=twoway}">` reads the selected tab's string value and writes changes back to `Section`. A literal `value` sets the initial tab. If the value does not match an enabled tab, Domleaf shows the first enabled tab and leaves the model value as it is.
- Click a tab or use Left and Right while a tab has focus. Home and End select the first and last enabled tabs. Keyboard navigation skips tabs with `disabled`.
- The selected panel has `active`. Domleaf hides the other panels and skips them when the user presses Tab. Their contents stay in the page when the user switches tabs.
- Name the tab list with `aria-label` or `aria-labelledby`. Domleaf links the tabs to their panels. Use `tabindex="0"` on a panel that needs a tab stop of its own.
- An open popup and the element that opened it both have `open`. The highlighted popup item has `active`. The selected item has `aria-selected="true"`.
- Domleaf sets the popup's `style` to place it below its opener, next to the parent menu item, or at the pointer. It adjusts the placement near the edge of the window.
- Use page styles to change how controls look.

## Components

- `<link rel="component" href="Card.html">` loads component definitions from a file.
- `<component name="app-card"><template>...</template></component>` defines a component.
- Every `<app-card>` element gets its own copy of the template. The application component factory supplies its data context; it may create a new model or return a shared one. The parent element's data context is not inherited automatically.
- In .NET, register `application.AddComponent("app-card", context => new CardModel(context.GetAttribute("title")))` before opening the page. The context contains the component element's attributes; it is not the parent model. Mark the returned model with `[BindableModel]`.
- Link component styles from the page. Styles use ordinary selectors and are not isolated per component; use the component tag or a class to scope them.

## Errors

- Invalid markup, a property or converter that fails, and a missing file are reported to the application.
- The element keeps what it showed before the error.

In .NET, subscribe to `Application.ProblemReported` before `Show` for binding and resource diagnostics. A missing initial page throws `FileNotFoundException`; native call failures throw `DomleafException`. An exception escaping a command, posted action or event handler ends the loop and is rethrown by `Run`. Expected user errors belong in model state, as in the folder-browser template's status message.

## Keyboard

- With Ctrl held, a letter in a non-Latin layout acts as the Latin letter on the same key, so Ctrl+C works in every layout.

## Limits

- Blitz is not a full browser. Some CSS, such as advanced filters and `position: sticky`, is missing or incomplete.
- Images larger than 2048 device pixels on either side are not drawn.
- The engine does not recover from a lost GPU device.
