# SDK distribution

Domleaf 0.4.2 supports Windows x64/MSVC and C ABI 6. Release builds the native core once. NuGet, the C++ SDK and the demo contain the same Release DLL.

## What users install

| Channel | File or package | Contents |
| --- | --- | --- |
| NuGet | `Domleaf` | .NET assembly, source generator, native DLL and licenses |
| NuGet | `Domleaf.Templates` | The `dotnet new domleaf-app` template |
| GitHub Release | `domleaf-native-0.4.2-windows-x64-msvc.zip` | Native DLL, import library, C header, C++ wrapper sources, CMake files and licenses |
| GitHub Release | `domleaf-cpp-template-0.4.2.zip` | Small CMake application with views, icon, resources and Debug/Release presets |
| GitHub Release | `domleaf-cpp-demo-0.4.2-windows-x64.zip` | Ready-to-run C++ Task Manager in a `cpp-demo` folder, with the native DLL, icon and licenses |
| GitHub Release | `SHA256SUMS.txt` | SHA-256 checksums for the three ZIP archives |

The public release has four assets. NuGet packages are published to NuGet.org. The demo is a separate archive; SDK archives do not contain sample executables, PDBs, Rust sources, tests or release scripts. GitHub also provides its usual source archives for the tag; those are not ready-built SDKs.

## C++ demo

Download `domleaf-cpp-demo-0.4.2-windows-x64.zip`, extract it and run `cpp-demo/Taskmgr.exe`. Keep the native DLL and icon beside the executable. HTML, CSS and translations are embedded in the EXE. No SDK, compiler or Rust installation is needed; Windows x64 and the [Microsoft Visual C++ x64 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist) are required.

## C++ applications

Install Visual Studio 2022 or later with **Desktop development with C++**, the Windows SDK and **C++ CMake tools for Windows** (CMake 3.24+ and Ninja). Download the C++ template ZIP from the release and extract it. In Visual Studio, choose **Open a local folder** and select the extracted project. Select the `release` or `debug` preset and build `DomleafApp`.

From an x64 Native Tools shell:

```powershell
cmake --preset release
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

CMake's standard [FetchContent](https://cmake.org/cmake/help/v3.24/module/FetchContent.html) downloads the matching native SDK, verifies its SHA-256 and builds the C++ wrapper with the application's compiler. The version and hash are filled into `CMakeLists.txt` when CI packs the template. The app links `Domleaf::Cpp`; CMake copies the native DLL beside the executable. There is no installation script or Rust build on the consumer's machine.

For an existing CMake project, use the template's `FetchContent_Declare` / `FetchContent_MakeAvailable` block and link `Domleaf::Cpp`. A manually extracted SDK can also be built and installed with standard CMake commands; consumers then use `find_package(Domleaf CONFIG REQUIRED)` with its installation prefix.

Debug and Release wrappers use the same Release Rust DLL and their matching dynamic MSVC CRT. Deployment machines need the Microsoft Visual C++ x64 Redistributable. MinGW, ARM64, UWP, static CRT, Linux and macOS are not supported.

## .NET applications

Install .NET SDK 10 and the Windows NativeAOT C++ prerequisites:

```powershell
dotnet new install Domleaf.Templates::0.4.2
dotnet new domleaf-app -n MyApp
dotnet publish .\MyApp\MyApp.csproj -c Release
.\MyApp\bin\Release\net10.0-windows\win-x64\publish\MyApp.exe
```

NuGet restores Domleaf and its dependencies. The native DLL is included in the package and copied to the publish directory.

The template is a folder browser with an editable path. Its `ICommand` loads file names in the background, then updates an `ObservableCollection<string>` and a status message on the UI thread. Expected file-system errors appear in that status. See the [markup reference](MARKUP.md) for bindings and commands.

Create `Application` on an STA thread and dispose it on that thread after `Run` returns. Calling `Run` recursively or disposing while `Show` or `Run` is active throws `InvalidOperationException`; use `Window.Close` from commands and events. Teardown closes all remaining managed windows even if a `Closed` handler throws, preserving the first failure. The application retains bound models but does not dispose application-owned models or services.

Use `Dispatcher.Post` for background results. It returns `false` after the loop ends, and shutdown drops queued work. The template's finite directory read may finish after closure; its result is discarded. Applications must stop ongoing producers themselves. `Run` installs a synchronization context, so start async UI work from a command or a posted action after the loop starts; shutdown work must not depend on continuations dispatched after the loop ends.

## Preparing and publishing a release

**CI** (`ci.yml`) runs on master pushes and pull requests. It builds/tests Rust, tests .NET and builds both sample applications.

**Release** (`release.yml`) runs when a `vX.Y.Z` tag is pushed. It builds the native core and C++ demo, collects dependency licenses, packs both SDKs, templates and the demo, and tests clean .NET/C++ installations. It then creates a GitHub draft with the ZIPs and checksums, publishes each NuGet package in its own job, makes the release public and tests the public downloads.

The native core is built once within Release and shared by both SDKs. CI and Release use the same Cargo cache. Third-party Rust dependencies are compiled into the DLL; they are not republished as separate packages.

To release:

1. Set the same version in Cargo, `hosts/dotnet/Directory.Build.props` and the .NET template's Domleaf package reference.
2. Push master and wait for CI success.
3. Create and push an annotated tag on that commit:

```powershell
git tag -a v0.4.2 -m "Release 0.4.2"
git push origin v0.4.2
```

The tag must match the package version. No workflow inputs or CI run IDs are required. Never move a tag for an already published release.

`distribution/pack.ps1` is the only packaging script. After the native core and C++ demo have been built in Release/x64, it creates three ZIPs, two NuGet packages and `SHA256SUMS.txt`. Release keeps this six-file set as the `packages` Actions artifact for 90 days. Only the ZIPs and checksum file are attached to GitHub Releases.

NuGet Trusted Publishing uses owner `Rckov`, repository `Rckov/Domleaf`, workflow `release.yml`, an empty environment and scopes `Domleaf` and `Domleaf.Templates`. Only the NuGet jobs request an OIDC token. No long-lived API key is stored.

If a job fails, the workflow stops. Use GitHub's **Re-run failed jobs** after resolving the cause; successful package jobs are not repeated. If a request failed after the server accepted a package or draft upload, inspect the server state before retrying. Duplicate package versions and existing release assets are not silently skipped or overwritten. There is no custom recovery engine. Retain the original artifacts until the release is complete.

## Binary compatibility

`domleaf.h` exposes C functions, fixed-width scalars, pointer/length views, opaque engine pointers and application-assigned IDs. Rust uses `extern "C"` and `repr(C)`; the supported platform uses the MSVC x64 calling convention.

Rust and external C++ tests independently check sizes and offsets: bytes/views 16, values 48, attributes 32, window options 56 and callbacks 144 bytes. Runtime checks enforce ABI 6.

Rust owns engines and error buffers; only `domleaf_free` and `domleaf_bytes_free` release them. The wrapper copies error text before freeing it through Rust. Callback text remains host-owned and Rust copies it before the next callback. C++ objects remain host allocations referenced by IDs, with retain/release callbacks. No STL/Rust collection, FILE or CRT allocation crosses the boundary for destruction by the other runtime.

Status-returning native exports catch unwinding panics. Allocation failure may terminate the process. C++ callbacks are noexcept and catch application exceptions. Posted-action exceptions remain in C++, stop the loop and are rethrown after the native call returns. Consumer tests exercise repeated error allocation/free and this callback path.

## Verification

`tests/distribution/CppConsumer.Tests.ps1` extracts the packaged template outside the checkout, removes Rust tools from PATH and tests Debug/Release builds, an installed CMake ABI consumer, native DLL identity and application startup. Before publication it uses the local SDK archive with the template's checksum; after publication it uses the public URL.

`tests/distribution/DotNetConsumer.Tests.ps1` installs the template into an isolated hive, restores packages in a fresh cache, publishes with NativeAOT, compares the native DLL and starts the application. Public NuGet packages also pass `dotnet nuget verify --all`.