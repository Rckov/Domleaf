# Core contract

## Ownership and handles

`Core` is bound to the thread that created it. Calls from another thread return `CoreError::WrongThread`.

Handles are opaque values tied to their owning core. The core rejects foreign, stale, destroyed, and cross-document handles. Replacing a document source keeps the document handle but invalidates its node handles. Removing a subtree invalidates its handles. Moving a live subtree does not.

## Documents

Documents contain UTF-8 HTML, author stylesheets, an optional `memory:` base URI, and a viewport. Blitz owns document, layout, text, focus, selection, scroll, and paint state. The core does not duplicate it.

The native ABI exposes owned node snapshots for language bindings. A snapshot contains the node kind, name, text, attributes, and child handles. Callers release the complete snapshot with `engine_node_snapshot_free`; its nested strings and arrays must not be freed separately.

Mutations and input can make a document dirty. Call `resolve` before reading geometry, hit testing, or rendering. Resolution is explicit. The caller supplies animation time as a monotonic duration.

Viewport dimensions are logical CSS pixels. Physical dimensions are `round(logical * scale_factor)`. Width, height, and scale factor must be finite, positive, and accepted by Blitz. Geometry and input use document coordinates.

Light and dark color schemes are supported. Reduced motion is not exposed by the pinned Blitz viewport.

## Resources and input

The resource registry accepts in-memory stylesheets, raster images, SVG documents, and fonts under `memory:` URIs. It rejects file paths, network URLs, and other URI schemes. Replacing a resource keeps its handle. Removing it invalidates the handle. Resource changes mark affected documents dirty.

Pointer, wheel, keyboard, text, IME, and focus input is sent through Blitz. The core returns `Click`, `Input`, `Focus`, and `Blur`. The pinned revision does not expose enough data for `Change` or `Submit`, so the core does not synthesize them.

## Rendering

Rendering uses GPU textures through AnyRender and Vello. GPU state is created with the first render target or presentation surface. Target dimensions are physical pixels and must fit Vello and the active GPU limits.

`render` requires a resolved document and does not copy pixels to the CPU. `readback_rgba8` is a separate diagnostic operation that returns tightly packed RGBA8 pixels. Output uses the renderer's sRGB and premultiplied-alpha behavior. ICC profiles, HDR, and wide-gamut output are not supported.

Win32 presentation surfaces render through the same adapter, device, and Vello renderer as offscreen targets. The caller keeps the `HWND` alive until the surface is destroyed. If GPU state already exists and its adapter cannot present to the window, surface creation fails instead of selecting another renderer or adapter.

## Known limitations

Blitz is not a complete browser engine. Advanced CSS and SVG filters, some border effects, emoji presentation, bidi editing, hit testing, and inheritance have known gaps. Image atlas capacity depends on the renderer and GPU.

Blitz has no public operation for evicting decoded images, SVG documents, or fonts. After a resource is replaced or removed, a document that already loaded the same URI may keep the old decoded value. The core reports `DiagnosticCode::CapabilityUnavailable` for this case.

Blitz Paint and AnyRender do not expose every filter, decode, or atlas failure. The core cannot report errors it does not receive from that pipeline.

The core does not hide these limitations by rewriting content, decoding resources a second time, substituting another renderer, or downscaling resources.
