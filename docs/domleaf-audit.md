# Domleaf core and API audit

## Baseline and evaluation

Initial revision: `2062588146fb0b5928a7eb794bf32776eefc7627` on master, clean working tree. Repository root is `src` below the working directory. Windows x64, .NET SDK 10.0.403, Cargo/Rust 1.91.0. Initial Rust workspace Release tests started; initial .NET test command exited 1 during restore without a diagnostic. These are not passing baselines.

Evaluate a single HTML/CSS application: install/reference the package, create an STA Application and Window, bind generated C# models, invoke commands, update a collection, dispatch background results, show errors, close and dispose, publish NativeAOT. Existing template and Task Manager establish these supported responsibilities; no replacement layout model is proposed.

## First milestone: Rust and ABI assessment before edits

Independent reviewers examined authored Rust core and native ABI. Core owns markup compilation, expression evaluation, dependency tracking, collections and controls. Native owns window/event/render lifecycle and explicit cross-language ownership. C# and C++ supply host callbacks. Preserve these boundaries, Rc object ownership, dependency-based invalidation, generated model accessors, ABI version checks and independently checked layouts.

R1: `binding/expression.rs::parse_placeholder` uses quote-unaware `rfind('|')`, misreading `{'a|b'}` and command string arguments as converters. Correct separator parsing; verify quoted pipes, OR and conversion.

R2: `binding/eval.rs::path` slices `[1..0]` when a two-way binding assigns the bare collection scope variable. Input and selection callers request its nonexistent owner. Reject with a diagnostic while preserving scoped property writes; regression-check both paths.

A1: `native/include/domleaf.h` limits callback lifetime to run, but free releases queued roots through callbacks. Specify callback/context lifetime through free and distinguish borrowed callback inputs from transferred outputs. Clarify valid pointer, non-null callback, no-unwind, thread and non-reentrant-free obligations. No ABI layout change proposed.

Investigations pending: combined explicit input action and two-way binding currently choose only the first event; pending native Open roots can be lost if request processing unwinds (no concrete production panic reproduced). Do not describe these hypotheses as fixed.

Coverage: core reviewer read all core modules except a small controls/mod.rs portion now being followed up. ABI reviewer read all 11 exports and native lib/model/app/tests, header, C++ application/model and public application header, CMake packaging, pack script, managed native declarations and xtask. Vendored engines excluded; no claim of cross-platform correctness or performance measurement.

## Second milestone: C# assessment and bounded plan

Public README links to source instead of a .NET usage guide. Template only demonstrates a scalar edit; collection, command, background and error workflows require studying Task Manager internals. Preserve Application/Window, standard notifications/ICommand and HTML/CSS; document their ordinary usage rather than inventing new APIs.

Confirmed lifecycle evidence: Application.Dispose marks disposed before End and native free; throwing Closed handlers abort cleanup and leave subsequent windows open. Wrong-thread disposal mutates state before rejection. Independent design review is in progress before implementation.

Skills read: code-simplification (the installed Simplificator), incremental-implementation, code-review-and-quality, systematic-debugging. Simplification is constrained by behavior and ownership; no speculative module rewrite is justified.

Core follow-up completed all authored modules. R3 is confirmed: Write and Command register Input but event_index selects one. Accepted correction executes same-node writes before explicit input commands, independent of attribute order; click bubbling remains unchanged. Existing binding fixtures will verify both orders and diagnostics.

C# reviewer covered all 26 runtime files, generator and generation template, packaging project, existing template, Task Manager startup/background loop and application tests. This is agent evaluation, not human usability testing. No API removal is justified. Generator member-hiding behavior remains an unconfirmed edge case requiring reproduction.

Reviewed intended usage keeps `using Application app = new(resources); app.Show(new Window(page) { DataContext = model }); app.Run();`. Before, users must infer collection notifications, ICommand, dispatcher and exception responsibilities from sample internals. After, the existing starter supplies a collection/action/background workflow and linked guide explains it end to end. Models remain generated, collection updates occur on the UI thread, background work posts results, expected errors become bound status, and application lifetime stays explicit.

Bounded implementation: Rust owner fixes R1-R3 and relevant existing binding tests/docs; native owner clarifies A1 and independently reviews teardown; managed owner fixes teardown, existing lifecycle regression, guide and existing template. Lead integrates and verifies. No new dependencies or ABI layout/version changes planned. Dispose during an active run will be rejected before mutation; callers close windows and dispose after Run returns. End must close all managed windows while retaining the first failure. Verification includes full Rust/.NET suites, builds, package consumer NativeAOT and supported C++ checks where environment permits. Accepted work is not complete until reviewed and verified.

## Evidence updates and implementation

A2 accepted after dependency inspection: pinned Blitz `window.rs::View::init` unwraps window creation; pinned AnyRender `window_renderer.rs::resume` expects successful surface/device creation. A failure opening the first queued window can unwind across `App::process` and drop remaining bare root IDs. Add an owning request-batch guard and injected-unwind reference-count regression. This is the sole serious-defect expansion of the bounded plan.

The representative template uses a folder browser rather than a synthetic item generator: filesystem work runs on a worker, the result/error updates the bound collection/status through Dispatcher.Post, and late results are discarded after shutdown. This exercises the established workflow without an extra command package or ongoing background service.

Primary references consulted for disposal ownership and cross-language unwind obligations: [.NET disposal](https://learn.microsoft.com/dotnet/standard/garbage-collection/implementing-dispose), [Rust FFI and unwinding](https://doc.rust-lang.org/nomicon/ffi.html#ffi-and-unwinding). These support explicit cleanup and non-unwinding callback contracts; no competing UI architecture was imported.

## Verification log

- Initial `cargo test --workspace --locked --release`: passed 15 binding tests and 1 native ABI test.
- Initial .NET restore failed under restricted network; `dotnet restore hosts/dotnet/tests/Domleaf.Tests.csproj -m:1` with approved network access passed. A no-restore dotnet test before assets existed did not execute tests and is not counted.
- Managed Release build with `--no-restore -m:1`: passed, no warnings/errors.
- `cargo fmt --all -- --check`: failed on pre-existing formatting throughout controls, tree and binding fixtures. No repository-wide formatting changes made.
- `cargo about generate --locked --fail --manifest-path native/Cargo.toml --config native/about.toml --output-file target/release/THIRD-PARTY-LICENSES.txt native/licenses.hbs`: passed.
- Initial C++ sample build compiled wrapper, then correctly stopped because native DLL had not yet been built; retry required after native build.

## Resulting usage and compatibility

Before, the starter exposed only `Name` with `<input value="{Name, mode=twoway}">`; implementing a useful workflow required inspecting sample services. After, its model exposes `Folder`, `Status`, `ObservableCollection<string> Files`, and `ICommand LoadFiles`:

```html
<input value="{Folder, mode=twoway}">
<button onclick="{LoadFiles()}">Load files</button>
<p>{Status}</p>
<template each="file in Files"><div>{file}</div></template>
```

The application creates `new MainViewModel(application.Dispatcher)` and supplies it as Window.DataContext. The worker captures its input on the UI thread and posts collection/status updates. Native pointers, callback storage and encoding remain wrapper responsibilities. The application still owns notification emission, expected error presentation, STA startup, resource embedding and service/background lifetime. The guide makes those responsibilities explicit.

No public types, exports or fields were removed, and ABI 6 remains unchanged. Native and managed packages are verified together; this audit does not authorize replacing already published 0.4.2 packages. Use the existing synchronized version/tag process for a future release. Migration: remove application workarounds that separately invoke an input command after a two-way edit; both now execute in documented order. Replace a writable bare `item` binding with `item.Property`. Close windows from callbacks and dispose after Show/Run returns. Quoted pipes now work as literal text. Cleanup failures preserve the first exception while still closing remaining windows.

Independent final source review: ABI reviewer approved managed teardown; C# reviewer approved R1-R3 and A2, including ownership and failure paths. Lead inspected the implementation and supporting call sites. No numerical score, human usability claim or performance improvement is inferred.

Remaining unaccepted hypothesis: a non-bindable derived member hiding a bindable base property may confuse generated member access; no reproduction was established. It is not part of the accepted implementation and is not represented as corrected. Windows/MSVC, Winit Windows window/icon APIs, COM/STA and native package naming are concrete platform coupling; Linux/macOS and future language bindings were not implemented or tested.

## Final disposition and integrated results

| Finding | Correction | Result |
| --- | --- | --- |
| R1 quoted pipe parsing | Quote-aware converter scan, preserving logical OR | Literal/argument/converter regression passes |
| R2 scope assignment panic | Reject missing property owner through existing diagnostics | Input and selection regressions pass; valid scoped property selection remains supported |
| R3 dropped input action | Stable writes-before-commands dispatch | Both attribute orders and independent action after failed write pass |
| A1 callback ownership documentation | Header specifies borrowed inputs, transferred outputs and callback lifetime through free | Header reviewed; ABI stays 6 |
| A2 pending roots lost on unwind | Owning request iterator releases unconsumed roots | Injected-unwind regression passes |
| CS-LIFETIME / CS-THREAD | Early thread/reentrancy validation, complete teardown, first-failure preservation, retained handle on rejected native free | Existing lifecycle suite and external dispose-before-run consumer pass |
| CS-DOC | Linked .NET guide and existing folder-browser template | Packaged NativeAOT template and public API workflow pass |

Final commands and outcomes:

- `cargo test --workspace --locked --release`: **19 binding + 2 native tests passed**, plus workspace/doc targets. Initial new-test compilation failed because CallError lacked Debug; corrected the test's error reporting without changing production types. One selection assertion initially expected display text; independent review confirmed the existing enclosing-row object contract and the corrected object-identity assertion passed. R1/R3 were reproduced before fixes; the initial R2 reproduction fixture was malformed, so no pre-fix runtime panic reproduction is claimed.
- `cargo build --locked --release --package domleaf-native`: passed for final sources.
- `dotnet test hosts/dotnet/tests/Domleaf.Tests.csproj -c Release --no-restore -m:1`: **4/4 passed against final DLL**. Sandbox testhost connection timed out; approved execution outside that restriction passed.
- `dotnet publish samples/dotnet-taskmgr/Taskmgr.csproj -c Release --no-restore -m:1 -o artifacts/taskmgr`: passed NativeAOT. Sandbox MSBuild task-server startup failed; approved execution passed, then final-DLL publication was verified.
- MSBuild `samples/cpp-taskmrg/TaskmgrCpp.vcxproj /p:Configuration=Release /p:Platform=x64`: passed. Sandbox PDB/linker failure was resolved by approved execution, without project configuration changes.
- `distribution/pack.ps1 -NativeDirectory target/release -OutputDirectory <scratch>/packages`: produced both NuGet packages, SDK/template/demo ZIPs and checksums. Existing package-readme advisories were informational.
- `tests/distribution/DotNetConsumer.Tests.ps1`: isolated template installation/cache, restore, NativeAOT publication, startup and DLL identity passed.
- `tests/distribution/CppConsumer.Tests.ps1`: fresh Debug and Release consumers, installed CMake SDK, ABI/error/callback tests, startup and DLL identity passed without Rust tools. Long scratch-path warnings did not prevent builds.
- Additional temporary package-only consumer: dispose-before-run with throwing first Closed handler, subsequent-window close, subscription release, idempotent disposal and stopped dispatcher passed. Template workflow verified one known fixture file, UI-thread collection update, missing-folder status, no binding/resource diagnostics and clean closure.
- Computer-use verification of the published NativeAOT template: mouse/keyboard path editing, missing-folder error, successful native/include listing containing domleaf.h, and window disappearance after close observed. This is agent GUI testing, not human usability research.
- Final native DLL SHA-256 shared by NuGet, C++ and published .NET consumers: `751CFE10C70835D5EB1BED904E7D93C0FBB0058A6A201608842A3453BD734651`.
- `git diff --check`: passed. Full rustfmt check retains baseline failures; unrelated formatting was left alone. CI does not mandate rustfmt, and all existing required build/test paths above passed.

All accepted corrections are implemented and independently reviewed. No remaining accepted blocker. Temporary consumers, package candidates and staging were removed after verification; ordinary ignored project build outputs remain. No remote push, release or package publication occurred. Coverage excludes vendored implementation except directly traced window/GPU panic sites, exhaustive C++ redesign, unsupported platforms and performance benchmarking.
