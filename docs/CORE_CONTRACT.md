# Core contract

## Parts

`engine-core` binds an HTML page to an application model. Its `Page` is a Blitz `Document`: Blitz owns the DOM, style, layout, text, focus, scroll, and paint state, and the page adds data binding on top.

`engine-native` is the C ABI in `native/include/engine.h`. It shows pages in windows through the Blitz shell (winit, Vello) and reaches the application through `EngineHostCallbacks`.

## Threads

The engine belongs to the thread that creates it; `engine_run` and `engine_free` must come from that thread. `engine_window_open`, `engine_window_close`, `engine_model_changed`, `engine_wake`, and `engine_quit` only queue work, so they may come from any thread and from inside a callback. The event loop applies the queue.

Callbacks run on the engine thread during `engine_run` and never nest. Text and bytes a callback returns must stay valid until the next callback.

A process can create one engine, and the engine can run once. On Windows the engine thread must be a single-threaded apartment.

## Model

The application owns the model objects; the engine refers to them by nonzero ids. Every object value the application returns carries one reference that the engine releases with `release`; the engine takes more references with `retain`. The engine holds a reference to every object a binding depends on, so an application may report changes only for referenced objects. Closing a window releases every reference its page holds.

`engine_model_changed(object, property)` evaluates again only the bindings that read that property. An empty property marks every property of the object and is also the notification for a changed collection. The page applies changes before its next frame.

## Markup

Text nodes and attribute values may contain placeholders `{expression}`. An expression is a property path (`Order.Customer.Name`), a quoted string, a number, `true`, `false`, `null`, `!`, `==`, `!=`, `&&`, `||`, `condition ? a : b`, parentheses, and an optional final `| converter`. A null object yields null for the rest of a path. The text of `<style>` and `<script>` is never a template.

The boolean attributes `hidden`, `checked`, `disabled`, `selected`, `readonly`, and `multiple` with a single placeholder are present when the value is true and absent otherwise. Values show as nothing for null, `true` or `false`, the shortest round-trip form of numbers, the text itself, or the display text of an object. Numbers compare by value; objects compare by id and then by the application's equality, and an object equals a text when its display text does, so `{State == 'Running'}` works for an enumeration.

`<template each="item in Items">` repeats its content for every item before the template element and reuses entries by position; when an entry gets another item, every binding inside it that reads the item variable, including those in nested templates, is evaluated again. A template takes either `each` or `if`, and a collection cannot be bound two-way. With `virtualize` and a positive `item-height` in CSS pixels, the template must contain one element; the page reads the item count and only the items of the rows that intersect the nearest scroll container plus two on each side, and spacer elements stand in for the other rows. The rows follow the layout of the previous frame.

`<template if="{Condition}">` places its content before the template element while the condition is true. When it turns false, the content is removed together with its bindings, components, and the references they hold; it is created anew when the condition turns true again.

`onclick`, `oninput`, `onfocus`, and `onblur` attributes with one placeholder run a command: `{Command}` or `{Command(argument)}` evaluates to a command object that the application checks with `can_execute` and runs with `execute`. Clicks bubble to the nearest ancestor with a click binding. An attribute placeholder with `mode=twoway` and a property path writes the text of `input` events back with `set_property`.

`<link rel="component" href="file.html">` loads a file whose `<component name="tag"><template>` elements define components. Each element with such a tag gets a model from `create_component` and a copy of the template content bound to that model.

Invalid markup, failing callbacks, failing converters, and files that do not load are passed to `report`; the affected node keeps its previous content.

## Windows

`engine_window_open` queues a window for a page and returns its id at once. It takes over the reference to the root object only when it succeeds. The page loads its stylesheets, images, fonts, and component files through `load_resource`, with relative references resolved against the page URI.

With `ENGINE_CHROME_CUSTOM` the window has no system frame. Elements with `data-window-drag` move the window; a second press within 500 ms and 2 CSS pixels of the first maximizes or restores it, as on a system title bar. Clicking an element with `data-window-action` set to `minimize`, `maximize`, or `close` performs that action; an action inside a drag region stays clickable.

While Control or Meta is held, a character key of a non-Latin layout is reported as the Latin letter of its physical key, so shortcuts such as Ctrl+C work in every keyboard layout.

`window_closed` reports a window closed by the user, by the page, or by `engine_window_close`, and a window that could not be opened. `engine_run` returns when the last window closes or after `engine_quit`; windows still open at `engine_quit` close without `window_closed`.

## Known limitations

Blitz is used with one change, kept in `third_party/blitz-dom`: a rebuilt style device keeps the record that styles use viewport units, so `vw` and `vh` follow every window resize even when the window reports an intermediate size before its first frame.

Blitz is not a complete browser engine. Advanced CSS and SVG filters, some border effects, emoji presentation, bidi editing, and inheritance have known gaps. `position: sticky` behaves as `relative`.

The renderer uses only the GPU backend native to the system: DX12 on Windows, Metal on macOS, Vulkan elsewhere; the `WGPU_BACKEND` environment variable overrides it. This change is kept in `third_party/wgpu_context`; without it wgpu also starts its OpenGL backend, whose hidden window thread never processes messages, so a keyboard layout switch blocks the engine thread. The same copy sub-allocates GPU resources from fixed 8 MiB blocks, because the default growing blocks leave tens of megabytes of video memory unused. Images wider or taller than 2048 device pixels are not drawn. A lost surface is reconfigured; a lost GPU device is not recreated.

winit is pinned to the beta release that the Blitz shell uses.
