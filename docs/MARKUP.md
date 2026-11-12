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
- Null, `true`, and `false` show as nothing.
- An object shows as its display text, `ToString` in .NET.
- Two objects are equal when they are the same object or the application says they are equal.
- An object equals a text when its display text matches, so `{State == 'Running'}` works for an enum.
- Text inside `<style>` and `<script>` is not read for placeholders.

## Attributes

- `hidden="{!Expanded}"` is present only while the value is true. The same works for `checked`, `disabled`, `selected`, `readonly`, and `multiple`.
- `value="{Query, mode=twoway}"` writes what the user types back to the property.
- `onclick="{Save}"` runs a command on click if the command allows it.
- `onclick="{Remove(item)}"` runs a command with an argument.
- A click goes to the nearest element with `onclick`, starting from the clicked one.
- `oninput`, `onfocus`, and `onblur` run a command on input, focus, and loss of focus.
- `data-window-drag` lets the user drag the window by the element. A double click on it maximizes or restores the window.
- `data-window-action="minimize"`, `"maximize"`, or `"close"` does that to the window on click.

## Templates

- `<template each="item in Items">` repeats its content for every item.
- Rows are reused by position. A row that gets a different item updates in place.
- `virtualize item-height="40"` on an `each` template creates only the rows near the visible area. The template must hold one element, and every row must be `item-height` CSS pixels tall.
- `<template if="{Condition}">` shows its content only while the condition is true.
- A template takes either `each` or `if`, not both.

## Components

- `<link rel="component" href="Card.html">` loads component definitions from a file.
- `<component name="app-card"><template>...</template></component>` defines a component.
- Every `<app-card>` element gets its own model from the application and its own copy of the template.

## Errors

- Invalid markup, a property or converter that fails, and a missing file are reported to the application.
- The element keeps what it showed before the error.

## Keyboard

- With Ctrl held, a letter in a non-Latin layout acts as the Latin letter on the same key, so Ctrl+C works in every layout.

## Limits

- Blitz is not a full browser. Some CSS, such as advanced filters and `position: sticky`, is missing or incomplete.
- Images larger than 2048 device pixels on either side are not drawn.
- The engine does not recover from a lost GPU device.