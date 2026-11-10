# Core contract

## Ownership and handles

`Core` is bound to the thread that created it. Calls from another thread return `CoreError::WrongThread`.

Handles are 64-bit values that carry their owning core, kind, slot, and generation; the C ABI passes them unchanged. The core rejects foreign handles, handles of another kind, and node handles of another document. A handle of a destroyed object reports `Destroyed` until its slot is reused and `Stale` afterwards. Replacing a document source keeps the document handle and makes its node handles stale. Removing a subtree destroys its node handles, whether the subtree was attached or detached. Moving a live subtree keeps them.

## Documents

Documents contain UTF-8 HTML, author stylesheets, an optional `memory:` base URI, and a viewport. Author stylesheets are inserted as `<style>` elements at the end of `<head>`, so they appear in node snapshots. Blitz owns document, layout, text, focus, selection, scroll, and paint state. The core does not duplicate it.

The native ABI exposes owned node snapshots for language bindings. A snapshot contains the node kind, name, text, attributes, and child handles; for a `<template>` element the children are those of its template content. Callers release the complete snapshot with `engine_node_snapshot_free`; its nested strings and arrays must not be freed separately.

Mutations, input, and resource changes make a document dirty. Call `resolve` before reading geometry, hit testing, rendering, or dispatching input. Resolution is explicit. The caller supplies animation time as a monotonic duration and asks `is_animating` whether more frames are needed.

The scrollport of a node is the padding box of the node or its nearest ancestor whose `overflow-x` or `overflow-y` is `auto`, `scroll`, or `hidden`, or the viewport when there is none.

Viewport dimensions are logical CSS pixels. Physical dimensions are `round(logical * scale_factor)`. Width, height, and scale factor must be finite, positive, and accepted by Blitz. Geometry and input use document coordinates.

Light and dark color schemes are supported. Reduced motion is not exposed by the pinned Blitz viewport.

## Resources and input

The resource registry accepts in-memory stylesheets, raster images, SVG documents, and fonts under `memory:` URIs. It rejects file paths, network URLs, and other URI schemes. A request for a URI that is not registered is passed to the resource loader when one is set; a URI that neither supplies stays open and reports `DiagnosticCode::MissingResource`; registering the URI later completes the request and marks the document dirty. Replacing a resource keeps its handle and reloads it in documents that reference it from `src` or `href`. Removing it invalidates the handle.

Pointer, wheel, keyboard, text, IME, and focus input is sent through Blitz. The core returns `Click`, `Input`, `Focus`, and `Blur`. The pinned revision does not expose enough data for `change` or `submit`, so the core does not synthesize them.

## Data binding

`bind_document` connects a document to a root model object supplied through a `ModelHost`. The host owns the objects; the core refers to them by nonzero ids. Every object value the host returns carries one reference that the core releases with `release`; the core takes more references with `retain`. Destroying or replacing a bound document releases every reference it holds.

Text nodes and attribute values may contain placeholders `{expression}`. An expression is a property path (`Order.Customer.Name`), a quoted string, a number, `true`, `false`, `null`, `!`, `==`, `!=`, `&&`, `||`, `condition ? a : b`, parentheses, and an optional final `| converter`. A null object yields null for the rest of a path. The text of `<style>` and `<script>` is never a template. The boolean attributes `hidden`, `checked`, `disabled`, `selected`, `readonly`, and `multiple` with a single placeholder are present when the value is true and absent otherwise. Values show as nothing for null, `true` or `false`, the shortest round-trip form of numbers, the text itself, or the host display text of an object. Numbers compare by value; objects compare by id and then by the host equality.

The core records the properties each binding reads. `model_changed(object, property)` evaluates again only the bindings that read that property; `None` marks every property of the object and is also the notification for a changed collection. Changed values are written to the document at the next `resolve`.

`<template each="item in Items">` repeats its content for every item before the template element and reuses entries by position. With `virtualize` and a positive `item-height` in CSS pixels, the template must contain one element; the core keeps the rows that intersect the nearest scrollport plus two on each side, and spacer elements stand in for the other rows.

`onclick`, `oninput`, `onfocus`, and `onblur` attributes with one placeholder run a command: `{Command}` or `{Command(argument)}` evaluates to a command object that the host checks with `can_execute` and runs with `execute`. Clicks bubble to the nearest ancestor with a click binding. An attribute placeholder with `mode=twoway` and a property path writes the text of `input` events back with `set_property`.

`<link rel="component" href="file.html">` loads a file whose `<component name="tag"><template>` elements define components. Each element with such a tag gets a model from `create_component` and a copy of the template content bound to that model.

Invalid markup, failing host calls, and failing converters produce `DiagnosticCode::BindingError` with the source and markup; the affected node keeps its previous content.

## Rendering

Rendering uses Direct3D 12 through wgpu, AnyRender, and Vello. GPU state is created with the first render target or presentation surface. Target dimensions are physical pixels and must fit Vello and the active GPU limits.

`render` requires a resolved document and does not copy pixels to the CPU. `readback_rgba8` is a separate diagnostic operation that returns tightly packed RGBA8 pixels. Output uses the renderer's sRGB and premultiplied-alpha behavior. ICC profiles, HDR, and wide-gamut output are not supported.

Win32 presentation surfaces render through the same adapter, device, and Vello renderer as offscreen targets. The caller keeps the `HWND` alive until the surface is destroyed. If GPU state already exists and its adapter cannot present to the window, surface creation fails instead of selecting another renderer or adapter. A window without a presentable frame, for example while minimized, yields no frame instead of an error.

When the GPU device is lost, the next render recreates the device, every presentation surface, and every offscreen target, and reports `DiagnosticCode::DeviceLost`. Offscreen targets lose their pixels; documents and handles stay valid.

## Native host

The C ABI reaches the application through `EngineHostCallbacks`, which implement the model host, converters, component factories, and an optional resource loader. While an engine call runs a callback, every other engine call returns `ENGINE_STATUS_REENTRANT`. Only `engine_model_changed`, `engine_wake`, and `engine_last_error_message` are allowed there. `engine_model_changed` and `engine_wake` may be called from any thread. Changes queue up and are applied at the next `resolve`. A wake calls `dispatch_posted` on the engine thread outside any engine call. When a window message leaves diagnostics, `diagnostics_available` asks the application to drain them.

`engine_window_create` creates a per-monitor DPI aware Win32 window for a document. The window drives input, IME, cursor, clipboard, title, frame pacing, and device recovery. Elements with `data-window-drag` act as caption areas. Clicking an element with `data-window-action` set to `minimize`, `maximize`, or `close` performs that action. `engine_run` runs the message loop until the last window closes. `engine_pump` processes pending messages for applications that own the loop. Applications that present documents in their own windows take the same requests with `engine_document_take_shell_requests`.

## Known limitations

Blitz is not a complete browser engine. Advanced CSS and SVG filters, some border effects, emoji presentation, bidi editing, hit testing, and inheritance have known gaps. Images larger than the image atlas, which Vello sizes from the device limits, are not drawn.

Blitz has no public operation for evicting decoded images, SVG documents, or fonts. After a resource is replaced or removed, a document that already loaded the same URI may keep the old decoded value, and resources referenced only from CSS `url()` are not reloaded. The core reports `DiagnosticCode::CapabilityUnavailable` for this case.

Blitz Paint and AnyRender do not expose every filter, decode, or atlas failure. The core cannot report errors it does not receive from that pipeline.

The core does not hide these limitations by rewriting content, decoding resources a second time, substituting another renderer, or downscaling resources.
