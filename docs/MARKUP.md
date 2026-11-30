# Markup

Domleaf shows HTML pages in native windows and binds them to application objects. See the main view in the [.NET template](../templates/dotnet-app/Views/MainView.html) or the [C++ template](../templates/cpp-app/Views/MainView.html).

Expressions in braces are Domleaf bindings, not JavaScript. Start with ordinary HTML and CSS, then bind only the values and actions the page needs. A model is optional for a static page; bindings and linked components require a model.

## Placeholders

In text, ordinary HTML attributes and component inputs, braces read a value from the model. In a Domleaf directive, the attribute name identifies the operation. Write a writable path in `bind:value`, an action in `on:click`, a condition in `if`, and an iteration such as `each="row in Rows"`, directly inside the quotes. A tree's `children="row.Children"` also reads an expression. Structural names such as the component's `name` and the property names in `parameters` are literal declarations.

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
- `bind:value="Query"` shows the property and writes what the user types back to it.
- `bind:checked="Enabled"` on a checkbox shows the property and writes the user's choice back.
- These attributes take a writable property path, such as `bind:value="item.Name"`, without braces. The existing `value="{Query, mode=twoway}"` and `checked="{Enabled, mode=twoway}"` syntax remains supported. Use one form per attribute; combining `value` with `bind:value`, or `checked` with `bind:checked`, reports a conflict and ignores the `bind:` attribute. Invalid paths or unsupported `bind:` targets report a problem and create no binding.
- `on:click="Save"` runs a command on click if the command allows it.
- A focused button (including button, submit and reset inputs) receives a click on Enter or Space. Space activates a focused checkbox or radio through its normal click and input behavior. Handled keydown events can call `PreventDefault()` to cancel activation. Disabled controls, modified shortcuts, composition and key repeats do not activate the control.
- `on:click="Remove(item)"` runs a command with an argument.
- A click goes to the nearest element with `on:click`, starting from the clicked one.
- `on:dblclick="Open(item)"` runs a command on double-click, using the same nearest-handler rule. It runs before the tree's default expand/collapse action; it does not replace the click events.
- Disabled native form controls and disabled list, tree, menu and tab items do not run click or double-click commands, including through their descendants.
- If a focused button becomes disabled, its key handlers stop running. Tab can still move focus to the next available control.
- `on:input`, `on:focus`, and `on:blur` run a command on input, focus, and loss of focus.
- On input, a two-way binding calls the setter once, reads the property back and applies the resulting state before `on:input` runs. A setter can trim text or normalize a selection. Rejected text remains visible for editing. A checkbox falls back to its last successful read, or its pre-click state on the first failed read. A selection falls back to its last successful read, initially no selection. Write and read failures are reported individually. An action argument that fails to evaluate also reports a problem and skips that action.
- A two-way binding must name a property. Within `each`, use `item.Property`; assigning the scope variable `item` itself reports a problem.
- Two-way writes belong on a single `value` placeholder of an input, textarea or selection control, or `checked` on an input (use it with a checkbox). Text, mixed interpolation, other attributes, event expressions and conditions are one-way. An unsupported `mode=twoway` reports a problem and keeps its one-way behavior; it never writes input into an unrelated property such as `placeholder`.
- `data-window-drag` lets the user drag the window by the element. A double click on it maximizes or restores the window.
- `data-window-action="minimize"`, `"maximize"`, or `"close"` does that to the window on click.

### Radio buttons

Use `bind:checked` for a writable boolean on each option. Radios share a group when they have the same nonempty name, tree and form owner. A checkbox with the same name stays independent. A user selection writes the peers that actually turned off in DOM order, then writes the newly selected option. Writes stop at the first failure. The group reads back its two-way values before the original target's single `on:input`. If several properties remain true, the first in DOM order is shown and a problem is reported. The application owns any correction to its model.

An already selected radio still receives its click handler. It emits no further input until the selection changes. Use `on:click` for actions that must run on repeated activation. One-way and unbound radios retain their local choice until a relevant model update or a new selection.

### Values written to model properties

Commands receive the original argument. Property setters on C# and C++ use the following common conversions.

| Target | Accepted values |
| --- | --- |
| Boolean | A boolean or the text `true` / `false`, ignoring ASCII case. |
| Integer | An integer in range, an exactly integral finite number in range, or signed decimal digits. The result must also fit the signed 64-bit wire value. |
| Float or double | A number or decimal text with an optional exponent. Both hosts accept `NaN` and signed infinity and preserve representable subnormals. Finite overflow reports an error. |
| String | Text unchanged, lowercase boolean, decimal integer, or a float formatted to 17 significant digits with a normalized exponent. Negative zero formats as `-0`. To write an object's label, bind its display property or supply a converter. |
| Nullable or optional | Null clears the value. All other inputs follow the underlying type. A compatible model reference retains its identity. |

Boolean and numeric parsing trims ASCII whitespace and consumes the entire string using a decimal point. Group separators and hexadecimal prefixes are rejected. For example, a numeric `1000.0` can set an integer, and the text `"1e3"` can set a float. To keep a localized number or the former string formatting, expose a string property or format it with an application converter. Additional .NET types such as enums and GUIDs retain their host-specific conversions.

## Actions in application code

Write an action expression directly inside `on:<event>`. For `on:click="Save"`, the model supplies an action named `Save`, and a click runs it with a null argument. `Save()` is equivalent. To supply one argument, use parentheses: `on:click="Sort('Name')"` passes the literal string `Name`, while `on:click="Sort(Name)"` reads the model property. Inside an `each` row, `on:click="Remove(item)"` passes the row object itself.

An expression can choose both the action and its argument: `on:click="Ready ? Save(item) : Explain('Not ready')"`. Only the selected branch is evaluated. A trailing converter transforms the action and preserves its argument. Existing pages using `onclick="{Save(item)}"` remain supported. To migrate that handler, write `on:click="Save(item)"`. Use one spelling per event on each element.

In C#, a public `Action` or `Action<object?>` property can expose a synchronous method or lambda without a command class:

```csharp
[Domleaf.BindableModel]
internal sealed class MainModel(Domleaf.Application application)
{
    public Action Quit => application.Quit;
}
```

```html
<button on:click="Quit">Exit</button>
```

Pass the model as the window's `DataContext`. `Action` ignores the markup argument; `Action<object?>` receives the value, including the original model object for an item. `Action<DomEvent>` receives event details and the same argument as `Parameter`. Other `Action<T>`, `Func<T>` and direct method names are not automatically adapted. Use `ICommand` when availability or asynchronous work needs to be managed, including existing command libraries. `Action` is always executable; an `async void` callback does not gain task lifetime or exception handling from Domleaf. Synchronous execution failures are rethrown by `Application.Run`.

In C++, `PropertyModel::bind_command` registers and retains a command in one step:

```cpp
class MainModel final : public domleaf::PropertyModel {
public:
    explicit MainModel(domleaf::Application& app) : PropertyModel(app) {
        bind_command("Quit", [&app](const domleaf::Value&) { app.quit(); });
    }
};
```

The callback receives one `Value`; without a markup argument it receives null. An optional predicate controls whether it can run. The returned `shared_ptr<Command>` is the registered object, so callers can keep it for `app.changed(*command)`. Names must be nonempty and unique within the model; an empty action is also invalid. These registration errors throw `std::invalid_argument`. Existing `Model` implementations and explicitly constructed `Command` objects remain supported. C++ callbacks are synchronous; application workers use `post` to return to the UI thread.

A primary `on:click` determines availability on buttons, button/submit/reset inputs and menu items. Raise `ICommand.CanExecuteChanged` or call `app.changed(*command)` to update their disabled state, including in an open menu. Changes to bound arguments or the selected command also update it. An explicit `disabled` or `disabled="{Busy}"` adds an independent restriction. A missing action or a failed predicate reports a problem and disables the control until a successful update. A list item remains selectable when its additional command is unavailable. On containers and for other handlers, the predicate governs only execution of that handler.

In C#, implement `IEventCommand : ICommand` when a command needs both availability and event details. Implement `Execute(object? parameter, DomEvent e)` for event dispatch. It receives the same argument as `e.Parameter`. Ordinary command execution still calls `ICommand.Execute(parameter)`. A delegate declared as `Action<object?>` receives the payload even when it could also accept a `DomEvent`.

A literal or comparison used directly as an action, such as `on:keydown="42"`, reports a problem when the view is bound. It leaves the event available to a matching handler on an ancestor. An invalid primary click action disables its button. A path, selected conditional branch or converter can supply an action dynamically.

## Event details and cancellation

The same syntax applies to keyboard and pointer events. The action can receive both the markup argument and the event details. In the pointer example below, C# exposes `item` as `DomEvent.Parameter`, and a C++ event callback receives it as its first `Value` parameter.

```html
<input on:keydown="HandleKey">
<div on:pointerdown="BeginDrag(item)">{item.Name}</div>
```

In C#, expose a public `Action<DomEvent>` property on the bindable model:

```csharp
public Action<Domleaf.DomEvent> HandleKey => e =>
{
    if (e.Key == "Escape")
    {
        e.PreventDefault();
        e.Document.QuerySelector("#search")?.Focus();
    }
};
```

In C++, add the event as a second callback parameter:

```cpp
bind_command("HandleKey", [](const domleaf::Value&, domleaf::DomEvent& e) {
    if (e.key == "Escape") {
        e.prevent_default();
        if (auto search = e.document().query_selector("#search")) search->focus();
    }
});
```

Existing one-argument C++ callbacks and C# `Action`, `Action<object?>` and `ICommand` continue to work. Event-aware callbacks require an actual DOM event; directly executing an event-only C++ command without one fails.

The engine supplies `keydown`, `keyup`, `pointerdown/up/move/cancel/enter/leave/over/out`, `mousedown/up/move/enter/leave/over/out`, `touchstart/end/move/cancel`, `wheel`, `scroll`, `click`, `dblclick`, `contextmenu`, `input`, `focus`, `blur`, `focusin`, `focusout` and `composition`. Prefix the complete name with `on:`, such as `on:pointermove`. `keypress` is recognized but not emitted by the current engine. Composition uses one engine event. Programmatic scrolling does not promise a `scroll` notification.

Keyboard, pointer, control and programmatic focus changes deliver `blur`, `focusout` on the old node, then `focus`, `focusin` on the new one. Focus and blur go directly to their targets. Focusin and focusout use the nearest matching handler. If a handler redirects focus, the first transition finishes before delivery of the next begins. A node removed before its turn receives no event.

`Target` is the original node and `CurrentTarget` owns the matching handler. A bubbling event uses the nearest matching handler, not every ancestor. Non-bubbling events and `input` stay on their target. Keyboard details include key, physical code, modifiers, repeat and composition state. Pointer details include type, buttons, coordinates and device pressure/tilt when supplied by the engine. Mouse and pen have no numeric device identifier; touch retains its identifier. `Value` contains native input text; for a selection object, pass the selected model property as the command argument. Fields unrelated to the event family are empty or zero.

**Event timing:** commands run synchronously before their event's default action. `PreventDefault()` skips that action only when `Cancelable` is true. It does not undo earlier events: canceling a click does not undo focus acquired on pointer-down. Pointer and compatibility mouse/touch events share the default action; canceling the pointer event also suppresses its compatibility callback. Canceling a click can suppress the engine's subsequent double-click generation. `input`, `focus` and `blur` report changes that already happened and are not cancelable. Two-way input writes still precede `on:input`.

Event text and scalar fields are copied and can be retained. DOM access and cancellation are valid only on the UI thread during the handler. They fail after it returns; this also rules out using them after an `await`. There is no propagation-control API or automatic task lifetime for handlers.

## Direct DOM access

Use the event's `Document` during a handler, or queue a callback on a shown window:

```csharp
window.UpdateDom(document =>
{
    if (document.QuerySelector("#status") is { } status)
    {
        status.Text = "Ready";
    }
});
```

```cpp
app.update_dom(window, [](domleaf::Document& document) {
    if (auto status = document.query_selector("#status")) status->set_text("Ready");
});
```

The callback always runs through the existing UI queue, including when requested inside another callback. Model notifications received before the request are applied to bindings before the callback reads the DOM; this does not force a new layout. A request for a window that closes before execution is discarded. Pending callbacks are released when the loop ends or the application is disposed. Use `Dispatcher.Post` or `post` when requesting work from another thread.

`Document` queries nodes by CSS selector and creates HTML elements or text nodes. `Node` exposes parent/children, text, attributes, insertion/removal, focus, bounds and scrolling. C# uses `Insert(child, before: null)` to append and C++ uses `append(child)`; both can insert before a child. `Document.ClearFocus`/`clear_focus` clears focus, while document scrolling addresses the viewport. Queries and child lists are snapshots. Bounds describe the latest layout in CSS pixels, so they do not force layout after a mutation. `ScrollIntoView`/`scroll_into_view` currently scrolls the viewport, not every nested scrolling ancestor.

Every node belongs to its supplying callback, including nodes returned by a query. `==` compares node identity within that callback, so two queries for the same node compare equal, as do `Target` and `CurrentTarget` when the handler is on the original target. Identity comparisons remain valid after the callback; DOM access does not. Nodes from different callbacks compare unequal. Copying or retaining a wrapper does not extend its lifetime. Cross-callback insertion, access from a worker thread, invalid selectors, deleted nodes and invalid tree operations fail. The document root cannot be removed or moved. Newly created nodes left detached are discarded at callback exit.

DOM writes do not write model properties, emit input events or compile new bindings/components. A later binding refresh can overwrite a value owned by that binding. Removing a subtree also releases its bindings and component references. For reactive UI, use model bindings and templates; direct access is available for operations such as focus, measuring, scrolling and imperative content.

## Templates

- `<template each="item in Items">` repeats its content for every item.
- Whitespace, including line breaks and tabs, may separate the variable, `in` and the collection expression. The variable cannot be `true`, `false` or `null`.
- Rows are reused by position. A row that gets a different item updates in place. If evaluating bound text or a text field for the new item fails, the affected text or field is cleared and the application receives a binding problem. A later successful read restores its value.
- `virtualize item-height="40"` on an `each` template creates only the rows near the visible area. The template must hold one element, and every row must be `item-height` CSS pixels tall.
- Whitespace and comments around that element do not count as extra rows.
- `<template if="Condition">` shows its content only while the condition is true. Existing templates with `if="{Condition}"` also work.
- A template takes either `each` or `if`, not both.

Names resolve first to the nearest loop variable with that name, then to a property of the current model. Use distinct aliases to refer to outer and inner rows. A loop or conditional does not replace the model; a component does. There are no reserved `root`, `parent` or `event` objects. `target` inside a context menu is the row that opened it.

In .NET, iteration requires the runtime collection to implement `System.Collections.IList`; arrays, `List<T>` and `ObservableCollection<T>` are examples. Declaring a property as `IReadOnlyList<T>` does not by itself make a custom collection iterable. `ICollection.Count` remains readable, and a `[BindableModel]` collection can also expose its own properties. A model implementing `IModelAccessor` supplies its own property contract. In C++, iterable models implement `size` and `at`; external mutations require `Application::changed`.

## Controls

- `<list-box bind:value="Current">` shows the current selection and writes the user's choice back to `Current`.
- `on:input="SelectionChanged"` on a list box, combo box, tree view or tab control runs after a user selection has been reconciled, for both mouse and keyboard. It also works without a value binding. Initial rendering and programmatic model changes do not emit this event.
- A `<list-item>` made by `each` writes the object from that row. Other list items use their `value` attribute or, if they have none, their text.
- Up, Down, Home, and End move the selection when the list box has focus.
- `<combo-box>` shows its own content. A click, Enter, Space, F4, or Alt+Down opens the `<list-box>` inside it. Up and Down change the selection while the list is closed.
- Put `bind:value="Selected"` and `on:input="Changed(Selected)"` on the combo box. Existing declarations on the inner list also work. The handler's `Target` and `CurrentTarget` identify its owner. A binding on one level and a handler on the other can be used together. When both levels declare a value or both bind an input action, Domleaf reports the conflict and uses the inner declaration. This also applies to a list created by a conditional template while that list is present.
- A `<menu-bar>` contains `<menu-item>` elements. Put a `<menu-list>` inside a menu item to add a submenu. Use `<hr>` to separate items.
- Click an item with an `on:click` command or press Enter while it is highlighted to run the command and close the menu. Arrow keys move through the open menu. Escape closes one level.
- `<context-menu id="rows">` opens at the pointer when the user right-clicks an element with `context-menu="rows"`. Inside that menu, `target` is the item from the clicked `each` row.
- Unavailable menu actions have `aria-disabled="true"` and cannot be activated by mouse or keyboard.
- `<tree-view>` with `<template each="node in Roots" children="node.Children">` shows a tree. Bind `value` to the selected node as in a list box.
- Each `<tree-item>` has `aria-level`. Rows with children also have `aria-expanded`. Click the `<tree-toggle>` or double-click the row to expand or collapse it. Right expands a branch and Left collapses it.
- Put one `<tab-list>` followed by its `<tab-panel>` elements directly inside `<tab-control>`. Add one `<tab-item>` to the list for each panel. Give the item and panel the same nonempty `value` and use a different value for each pair.
- `<tab-control bind:value="Section">` reads the selected tab's string value and writes changes back to `Section`. When a bound value has no enabled match, all panels stay hidden. Tab focuses the first enabled tab without selecting it. Enter or Space selects the focused tab. An unbound control still defaults to the first enabled tab.
- Click a tab or use Left and Right while a tab has focus. Home and End select the first and last enabled tabs. Keyboard navigation skips tabs with `disabled`.
- The selected panel has `active`. Domleaf hides the other panels and skips them when the user presses Tab. Their contents stay in the page when the user switches tabs.
- Name the tab list with `aria-label` or `aria-labelledby`. Domleaf links the tabs to their panels. Use `tabindex="0"` on a panel that needs a tab stop of its own.
- An open popup and the element that opened it both have `open`. The highlighted popup item has `active`. The selected item has `aria-selected="true"`.
- Domleaf sets the popup's `style` to place it below its opener, next to the parent menu item, or at the pointer. It adjusts the placement near the edge of the window.
- Use page styles to change how controls look.

## Components

- `<link rel="component" href="Card.html">` loads component definitions from a file. Binding errors in a linked template include the URI of the file that defines it.
- `<component name="app-card"><template>...</template></component>` defines a component.
- Every `<app-card>` element gets its own copy of the template. The application component factory supplies its data context; it may create a new model or return a shared one. The parent element's data context is not inherited automatically.
- In .NET, register `application.AddComponent("app-card", context => new CardModel(context.GetAttribute("title")))` before opening the page. The context contains the component element's attributes; it is not the parent model. Mark the returned model with `[BindableModel]`.
- Link component styles from the page. Styles use ordinary selectors and are not isolated per component; use the component tag or a class to scope them.
- Factory attributes are an initial string snapshot. Updating an attribute or reusing a loop row does not recreate the component model. C# attribute lookup ignores case; C++ factories receive lowercase attribute keys in a case-sensitive map. Declare reactive inputs as described below, or share an observable model explicitly.
- A factory returning no model does not inherit its parent's model. It leaves the component uninstantiated and reports a problem. Component definitions are loaded from the linked files; an inline definition alone does not register a component.

Declare writable component model properties in the linked definition:

```html
<component name="app-card" parameters="Title Item">
    <template>
        <h2>{Title}</h2>
        <button on:click="Open(Item)">Open</button>
    </template>
</component>
```

This page lets a user filter rows, select one and open its details. Its model supplies the filtered `Rows` collection and writable `Query` and `SelectedRow` properties. The linked component above receives the selected object.

```html
<!doctype html>
<html lang="en">
    <head>
        <title>Rows</title>
        <link rel="component" href="Card.html">
    </head>
    <body>
        <label for="query">Filter rows</label>
        <input id="query" type="search" bind:value="Query">
        <list-box aria-label="Results" bind:value="SelectedRow">
            <template each="row in Rows">
                <list-item>{row.Name}</list-item>
            </template>
        </list-box>
        <template if="SelectedRow != null">
            <app-card title="{SelectedRow.Name}" item="{SelectedRow}"></app-card>
        </template>
    </body>
</html>
```

Register the existing factory API, for example `application.AddComponent("app-card", _ => new CardModel())` in C#, or `app.add_component("app-card", [&app](const domleaf::Application::Attributes&) { return std::make_shared<CardModel>(app); })` in C++. `CardModel` exposes writable `Title` and `Item` properties using the normal model mechanism and an `Open` command. No component base class or subscription interface is required.

Declare each name in `parameters` with the spelling of its model property. Instance attributes match ASCII letters without regard to case. All other characters must match exactly: `TITLE` matches `Title`, while `заголовок` and `Заголовок` are distinct. The same rule determines duplicate names in a declaration. Invalid or duplicate names report a problem and prevent registration of the definition. A single placeholder passes its actual value, including null, booleans and the original object. Literal and interpolated text passes a string through the host's existing property conversion. Attributes retain their ordinary DOM rendering for CSS and the factory's initial snapshot.

The factory runs once per component instance. Supplied inputs are assigned before the component's own bindings are instantiated; omitted inputs leave factory defaults intact. Parent notifications and reused loop rows update those properties on the existing model. Domleaf invalidates bindings that read the assigned property, so the child does not need to raise a notification for that assignment. Other affected properties, including computed properties, and changes made by application code still follow the normal notification contract.

Inputs flow from parent to child. A child setter does not write the parent automatically; use commands to request parent changes or explicitly share an observable model. `mode=twoway` is not supported for component inputs. Distinct object references are passed even when the objects compare equal. A failed evaluation leaves the last input in place. Setter failures are reported and a later valid update can retry; Domleaf cannot roll back side effects inside application setters. Factories returning a shared model intentionally share its input state between instances.

## Errors

- Invalid markup, a property or converter that fails, and a missing file are reported to the application.
- A failed read or conversion reports a problem. The editing and selection fallback rules above determine what remains visible.

In .NET, subscribe to `Application.ProblemReported` before `Show` for binding and resource diagnostics. A missing initial page throws `FileNotFoundException`; native call failures throw `DomleafException`. An exception escaping a command, posted action or event handler ends the loop and is rethrown by `Run`. Expected user errors belong in model state, as in the folder-browser template's status message.

## Keyboard

- With Ctrl held, a letter in a non-Latin layout acts as the Latin letter on the same key, so Ctrl+C works in every layout.

## Migrating existing views

| Previous usage | Current behavior and migration |
| --- | --- |
| `onclick="{Sort('Name')}"` | `on:click="Sort('Name')"` passes the same literal key. Replace the attribute and remove the outer braces. Use `on:click="Ready ? Select(item) : Explain('busy')"` when the branches need different arguments. |
| A call in displayed text or a nested call such as `Select(Find())` | Expose the computed result as a model property, for example `{Result}` or `on:click="Select(Result)"`. Unknown event names report a problem at binding time. |
| A separate `disabled` property used only to mirror a button's predicate | Raise the command's availability notification. Keep a bound `disabled` for an additional restriction such as a page-wide lock. |
| `bind:value` and `on:input` on the list inside a combo | Existing pages keep working. New views can put both declarations on the combo. A program that inspects the event target should use the element that owns its handler. |
| An invalid bound tab value used to show a default panel | Initialize the model to the intended tab to show that panel at startup. |
| A focus workaround that forwarded programmatic changes by hand | Subscribe to `on:focusin` or `on:focusout` on the container and remove the duplicate forwarding. |
| Separate setters manually unchecking the other radios | Give the group a common name and form owner. Domleaf writes the changed peers before the selected radio. Use `on:click` to observe repeated activation. |
| A C++ window relied on the old 800 × 600 default | The shared default is 960 × 640. Set `WindowOptions.width` and `height` explicitly to retain the previous size. |

## Limits

- Events follow the current engine's delivery and default actions, not a complete browser event model. Only recognized engine event names can bind commands; custom event registration and full propagation control are not exposed.
- Bindings do not execute scripts or arbitrary methods, perform arithmetic, index collections, accept multiple command arguments or chain converters. Put those operations in application code. An unmatched opening brace remains literal text.
- Linked resources load through the application's provider. Cross-document navigation and HTML form submission are not connected to application routes or commands; same-document fragment links can scroll to their target.
- Direct DOM access does not expose a complete browser CSSOM, HTML parsing through `innerHTML`, canvas or custom-widget handles.
- File input and custom widgets are not enabled in this build.
- Blitz is not a full browser. Some CSS, such as advanced filters and `position: sticky`, is missing or incomplete.
- Images larger than 2048 device pixels on either side are not drawn.
- The engine does not recover from a lost GPU device.