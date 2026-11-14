# SDK distribution

Domleaf 0.4.0 supports Windows x64/MSVC and C ABI 6. CI builds the native core once. NuGet and the C++ SDK contain the same Release DLL.

## What users install

| Channel | File or package | Contents |
| --- | --- | --- |
| NuGet | `Domleaf` | .NET assembly, source generator, native DLL and licenses |
| NuGet | `Domleaf.Templates` | The `dotnet new domleaf-app` template |
| GitHub Release | `domleaf-native-0.4.0-windows-x64-msvc.zip` | Native DLL, import library, C header, C++ wrapper sources, CMake files and licenses |
| GitHub Release | `domleaf-cpp-template-0.4.0.zip` | Small CMake application with views, icon, resources and Debug/Release presets |
| GitHub Release | `release-set.json`, `SHA256SUMS.txt` | Candidate identity and checksums for verification and publication recovery |

The public release has four assets. NuGet packages are published to NuGet.org. Sample executables, PDBs, Rust sources, tests and release scripts are not included in the SDK archives. GitHub also provides its usual source archives for the tag; those are not ready-built SDKs.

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
dotnet new install Domleaf.Templates::0.4.0
dotnet new domleaf-app -n MyApp
dotnet publish .\MyApp\MyApp.csproj -c Release
.\MyApp\bin\Release\net10.0-windows\win-x64\publish\MyApp.exe
```

NuGet restores Domleaf and its dependencies. The native DLL is included in the package and copied to the publish directory.

## Preparing and publishing a release

There are two workflows:

1. **CI** (`ci.yml`) runs on master pushes, pull requests and manual dispatch. It validates versions, builds/tests Rust, tests .NET, builds both samples, packs the SDKs and verifies clean .NET/C++ consumers and publication recovery. A successful master run uploads the six-file `release-candidates` artifact.
2. **Publish verified release** (`publish.yml`) is manually dispatched from master with that CI run's `candidate_run_id`. It publishes the exact verified files to NuGet and GitHub, then installs the public packages and C++ template. It does not build or pack again.

Third-party Rust dependencies are restored from Cargo's locked sources and compiled into the native DLL. They are not republished as separate packages. C++ consumers download only the SDK; .NET consumers use normal NuGet restore.

Before a release, synchronize Cargo, `hosts/dotnet/Directory.Build.props` and the .NET template's package reference. `distribution/validate.ps1` checks these versions. Push master and wait for CI success, then tag the exact verified commit:

```powershell
git tag -a v0.4.0 <verified-ci-commit> -m "Release 0.4.0"
git push origin v0.4.0
gh workflow run publish.yml --ref master -f candidate_run_id=<ci-run-id>
```

A tag push alone does not publish. Never move an existing release tag. Publish accepts only a successful master CI run from this repository, verifies its commit is an ancestor of trusted master, and checks the remote tag before requesting credentials. Publishing scripts come from master, not the downloaded artifact.

CI caches Cargo downloads and Release build outputs. Rust tests use the same Release dependency compilation as the native build. Each run still executes Cargo, all checks and packaging. Consumer tests use fresh directories and caches. The pinned `cargo-about` executable is downloaded with a verified checksum to collect dependency licenses.

## Candidate files and recovery

`distribution/pack.ps1` writes exactly six files: the two ZIPs, two NuGet packages, `release-set.json` and `SHA256SUMS.txt`. The schema-2 manifest records the version, source commit and hashes of all four payloads. The public checksum file covers the two ZIPs and the manifest; its manifest digest also pins the internal NuGet candidates.

Candidates have 90-day retention. Keep an exact verified copy before expiry if publication is unfinished. Never rebuild or modify a candidate set after publication has started.

NuGet Trusted Publishing uses owner `Rckov`, repository `Rckov/Domleaf`, workflow `publish.yml`, an empty environment and scopes `Domleaf` and `Domleaf.Templates`. Only the publish job has `contents: write` and `id-token: write`. No long-lived API key is stored.

Publication first checks existing packages/assets, creates a draft and uploads the checksum inventory before pushing any NuGet package. Existing NuGet packages must pass `dotnet nuget verify --all` and match the candidate's exact ZIP entry names and uncompressed bytes, excluding only the repository signature. GitHub assets must match whole-file SHA-256. Any conflict stops publication.

After a partial push, upload failure or interrupted smoke test, rerun Publish with the **same candidate_run_id**, or rerun its failed jobs. It performs only missing operations. It never uses `--skip-duplicate`, rebuilds packages or overwrites uploaded files. Only an exact-name, zero-byte GitHub `starter` upload in a draft may be removed and retried. NuGet and GitHub publication are not one atomic transaction.

## Binary compatibility

`domleaf.h` exposes C functions, fixed-width scalars, pointer/length views, opaque engine pointers and application-assigned IDs. Rust uses `extern "C"` and `repr(C)`; the supported platform uses the MSVC x64 calling convention.

Rust and external C++ tests independently check sizes and offsets: bytes/views 16, values 48, attributes 32, window options 56 and callbacks 144 bytes. Runtime checks enforce ABI 6.

Rust owns engines and error buffers; only `domleaf_free` and `domleaf_bytes_free` release them. The wrapper copies error text before freeing it through Rust. Callback text remains host-owned and Rust copies it before the next callback. C++ objects remain host allocations referenced by IDs, with retain/release callbacks. No STL/Rust collection, FILE or CRT allocation crosses the boundary for destruction by the other runtime.

Status-returning native exports catch unwinding panics. Allocation failure may terminate the process. C++ callbacks are noexcept and catch application exceptions. Posted-action exceptions remain in C++, stop the loop and are rethrown after the native call returns. Consumer tests exercise repeated error allocation/free and this callback path.

## Verification

`verify-cpp.ps1` extracts the packaged template outside the checkout and removes Rust tools from PATH. Before publication it substitutes the local candidate archive path for the public URL, retaining the checksum check. It builds Debug/Release, installs and tests a separate `find_package` ABI consumer, compares DLLs and starts each app. Public smoke uses the unchanged release URL. Download tests reject missing and corrupted SDK archives.

`verify-dotnet.ps1` uses an isolated template hive and package cache, restores the candidate package, performs NativeAOT publish, compares the DLL with the SDK ZIP and starts the app. `Recovery.Tests.ps1` covers partial failures, lost responses, repeated completion, candidate/signature/content conflicts and a real repository-signed package.