# SDK distribution

Domleaf 0.4.0 supports Windows x64/MSVC, C ABI 6. A frozen Release native archive supplies the byte-identical DLL to NuGet and C++.

## Channels and prerequisites

- GitHub Releases: `domleaf-native-<version>-windows-x64-msvc.zip`, C++ template, Task Manager samples, the two NuGet packages, `release-set.json` and `SHA256SUMS.txt`.
- NuGet: `Domleaf` and `Domleaf.Templates`.
- C++: the versioned Domleaf Git vcpkg registry downloads the native ZIP with pinned SHA-512 and builds only the C++ wrapper. No Cargo, Rust installation, engine source clone or fallback is used.

The native ZIP includes the DLL, import library, C header, minimal C++ wrapper source/build files, ABI consumer tests and licenses. It excludes Rust sources and native debug symbols. Debug and Release wrappers use the same Release DLL. SHA-256 checks release files and DLL identity; it does not replace the port's SHA-512.

C++ requires Windows x64, Visual Studio Build Tools 2022+ with Desktop development with C++, Windows SDK, CMake 3.24+, Ninja, Git and PowerShell 5.1+. Open an x64 Native Tools shell. Install the current Microsoft Visual C++ x64 Redistributable on deployment machines. Rust is not required.

```powershell
$version = '0.4.0'
$archive = "domleaf-cpp-template-$version.zip"
Invoke-WebRequest "https://github.com/Rckov/Domleaf/releases/download/v$version/$archive" -OutFile $archive
Expand-Archive $archive -DestinationPath .
Set-Location "domleaf-cpp-template-$version"
.\bootstrap-vcpkg.ps1
cmake --preset release
cmake --build --preset release
.\out\build\release\DomleafApp.exe
cmake --preset debug
cmake --build --preset debug
```

Bootstrap clones only pinned vcpkg. CMake uses `find_package(Domleaf CONFIG REQUIRED)`, `Domleaf::Cpp` and `TARGET_RUNTIME_DLLS`; no manual library paths are needed. MinGW, ARM64, UWP, static CRT, Linux and macOS are not supported.

.NET requires Windows x64, .NET SDK 10 and the NativeAOT C++ build prerequisites:

```powershell
dotnet new install Domleaf.Templates::0.4.0
dotnet new domleaf-app -n MyApp
dotnet publish .\MyApp\MyApp.csproj -c Release
.\MyApp\bin\Release\net10.0-windows\win-x64\publish\MyApp.exe
```

## Binary compatibility

`domleaf.h` exposes C functions, fixed-width scalars, pointer/length views, opaque engine pointers and application-assigned IDs. Rust uses `extern "C"` and `repr(C)`; the supported platform uses the MSVC x64 calling convention.

Rust and external C++ tests independently check sizes and offsets: bytes/views 16, values 48, attributes 32, window options 56 and callbacks 144 bytes. Runtime checks enforce ABI 6.

Rust owns engines and error buffers; only `domleaf_free` and `domleaf_bytes_free` release them. The wrapper copies error text before freeing it through Rust. Callback text remains host-owned and Rust copies it before the next callback. C++ objects remain host allocations referenced by IDs, with retain/release callbacks. No STL/Rust collection, FILE or CRT allocation crosses the boundary for destruction by the other runtime.

Status-returning native exports catch unwinding panics. Allocation failure may terminate the process; it is not an exception transport contract. C++ callbacks are noexcept and catch application exceptions. Posted-action exceptions remain in C++, stop the loop and are rethrown after the native call returns. Consumer tests exercise repeated error allocation/free and this callback path.

Debug consumers use their Debug CRT; the native DLL uses Release CRT. The DLL imports Windows system libraries, UCRT and VCRUNTIME140.dll. Building the wrapper with the consumer compiler avoids shipping a C++ static library from a different toolset.

## Freeze, register, verify, publish

The native archive hash must exist before the port commit, and the registry commit must exist before the starter archive. Three workflows make that ordering explicit:

1. `native.yml` (**Native candidate**) builds/tests Rust once and uploads `native-candidate`.
2. The operator registers that archive's SHA-512, commits the port and versions database, then pins the registry commit in the starter.
3. `release.yml` (**Release**, input `native_run_id`) downloads the same frozen archive, validates its SHA-512, packages NuGet/templates/samples and verifies consumers. It uploads `release-candidates` and never publishes.
4. `publish.yml` (**Publish verified release**, input `candidate_run_id`) downloads a successful Release run's exact candidates. It has no build/pack steps. It verifies the actual remote tag commit, resumes publication and runs public consumer smoke tests.

A tag push alone does not publish. Before first GitHub execution the workflow definitions must exist on the default branch. Pushes, dispatches and publishing require operator authorization.

For a release, synchronize versions with `validate.ps1`, then:

```powershell
gh workflow run native.yml --ref <source-branch>
gh run download <native-run-id> -n native-candidate -D <native-directory>
./distribution/register-native.ps1 -Archive <native-archive>
# Commit ports/domleaf before indexing its tree.
vcpkg x-add-version domleaf --x-builtin-ports-root=ports --x-builtin-registry-versions-dir=versions
# Commit versions, then pin that commit in templates/cpp-app/vcpkg-configuration.json.
./distribution/validate-registry.ps1
# Commit and push the preserved history after authorization.
gh workflow run release.yml --ref <release-branch> -f native_run_id=<native-run-id>
# Wait for success; tag the exact verified commit and push the annotated tag after authorization.
gh workflow run publish.yml --ref master -f candidate_run_id=<release-run-id>
```

For still-unpublished 0.4.0 only, use `x-add-version --overwrite-version` to replace the previous local entry. Never overwrite a published version.

Preserve registry commits with normal/`--no-ff` merges. Squash/rebase must not discard a pinned baseline. `validate-registry.ps1` checks ancestry and exact port tree identity. Merge the verified candidate commit into master without changing it before publication. The publish workflow runs only from master, verifies that the candidate commit is its ancestor, and executes privileged scripts from that trusted master snapshot. Candidate artifacts are data, not executable publishing scripts. It checks the remote tag before requesting the NuGet token.

Publish registry history before the final workflow: prepublication tests seed the exact native archive locally; its public URL becomes available when the draft is published. This removes a circular dependency without replacing the binary path with a source build.

The checked-in SHA-512 currently identifies a locally prepared candidate, not a public asset. Before first publication repeat native preparation and registration using an actual GitHub Native candidate run. Keep the successful Release artifact. If it expires and no complete verified copy remains, stop rather than rebuilding a version whose publication has started.

## Credentials and recovery

NuGet Trusted Publishing: owner `Rckov`, repository `Rckov/Domleaf`, workflow **publish.yml**, empty environment, scopes `Domleaf` and `Domleaf.Templates`. Update the previous release.yml policy before publishing. Only the publish job requests `contents: write` and `id-token: write`; artifact retrieval requires `actions: read`. No long-lived API key is stored.

Publication preflights all existing packages/assets, creates a draft, and uploads the checksum inventory before any NuGet push. Published packages must pass `dotnet nuget verify --all`; exact ordinal ZIP names and uncompressed bytes must match, excluding only canonical root `.signature.p7s`. Repository signing changes the container, so whole-nupkg hashes are not compared with NuGet.org. GitHub assets must match whole-file SHA-256. Conflicts block publication.

After a partial push, upload failure or interrupted smoke, rerun **Publish verified release with the same candidate_run_id**, or rerun its failed jobs. It verifies existing components and performs only missing operations. No `--skip-duplicate`, rebuild or overwrite is used. Only an exact-name zero-byte GitHub `starter` asset in a draft may be deleted by ID and uploaded again; uploaded assets are never replaced.

If NuGet accepted a push but ingestion is not visible yet, wait and retry the same candidates. An ID/version match alone never proves identity. The draft becomes public only after both packages and all assets succeed. Git registry, NuGet and GitHub Releases are not an atomic transaction.

## Verification

`verify-cpp.ps1` extracts the packaged starter outside the checkout, removes PATH entries exposing cargo/rustc/rustup, redirects their homes, disables binary caches and creates fresh registry/download/install caches. Only the frozen native ZIP is seeded, and the real vcpkg helper still checks SHA-512. Debug/Release builds run ABI and application tests and compare all installed/runtime DLLs. `-Public` removes that seed to exercise the real release URL.

`verify-dotnet.ps1` uses an isolated template hive and package cache, restores from a local feed, performs NativeAOT publish, compares the DLL with the native ZIP and starts the app. `Recovery.Tests.ps1` covers partial failures, lost responses, repeated completion, candidate/signature/content conflicts and an optional real signed package.

GitHub-hosted execution, OIDC and public URLs remain external gates until their workflows actually run. YAML validation alone does not establish release readiness.
