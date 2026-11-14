# SDK distribution

Domleaf 0.4.0 supports Windows x64/MSVC, C ABI 6. A frozen Release native archive supplies the byte-identical DLL to NuGet and C++.

## Channels and prerequisites

- GitHub Releases: `domleaf-native-<version>-windows-x64-msvc.zip`, `domleaf-cpp-template-<version>.zip`, `release-set.json` and `SHA256SUMS.txt`.
- NuGet: `Domleaf` and `Domleaf.Templates`.
- C++: the versioned Domleaf Git vcpkg registry downloads the native ZIP with pinned SHA-512 and builds only the C++ wrapper. No Cargo, Rust installation, engine source clone or fallback is used.

The native ZIP includes the DLL, import library, C header, minimal C++ wrapper source/build files and licenses. It excludes Rust sources and native debug symbols. Debug and Release wrappers use the same Release DLL. SHA-256 checks release files and DLL identity; it does not replace the port's SHA-512.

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

## Artifact inventory

Names below are for 0.4.0. `Get-ReleasePayloadNames` defines the four payload names. `pack-release.ps1` writes their SHA-256 values to the single canonical `release-set.json`; the public checksum file is derived from that set and the manifest's own hash.

| Component / file | Purpose and contents | Producer | Storage | Destination / consumer | Version / checksum | Initiator and permissions |
| --- | --- | --- | --- | --- | --- | --- |
| `domleaf-native-0.4.0-windows-x64-msvc.zip` | Runtime DLL, import library, C header, six C++ headers/sources, two CMake files, native metadata, LICENSE, NOTICE and third-party licenses | Native workflow, `pack-native.ps1` | `native-candidate` (90 days); copied unchanged into `release-candidates` | GitHub Release; vcpkg and direct CMake consumers | 0.4.0, ABI 6; port SHA-512, candidate SHA-256, DLL SHA-256 | Operator dispatches Native; read-only job uploads Actions artifact. Publish uploads public asset with `contents: write` |
| `domleaf-cpp-template-0.4.0.zip` | Minimal app, views/icon/resources, CMake presets, vcpkg manifest/registry baseline, pinned bootstrap, README and local-output ignore rules | Release, `pack-release.ps1` | `release-candidates` (90 days) | GitHub Release; C++ application authors | 0.4.0; candidate SHA-256; pinned vcpkg/registry commits | Operator dispatches Release with native run ID; Publish uploads asset |
| `Domleaf.0.4.0.nupkg` | .NET assembly, source generator, frozen native DLL and licenses | Release, `dotnet pack` via `pack-release.ps1` | `release-candidates` (90 days) | NuGet.org only; .NET applications | 0.4.0; internal SHA-256; signed server package verified by signature and uncompressed payload | Publish uses NuGet Trusted Publishing OIDC token scoped to package |
| `Domleaf.Templates.0.4.0.nupkg` | `domleaf-app` template, exact Domleaf dependency, project/source/views/icon and license | Release, `dotnet pack` via `pack-release.ps1` | `release-candidates` (90 days) | NuGet.org only; `dotnet new install` | 0.4.0; same signing/content rules | Same scoped Publish token |
| `release-set.json` | Schema, version, candidate commit, native run ID and hashes of all four payloads | `pack-release.ps1` | `release-candidates` and GitHub Release | Publication/recovery and verification | Own SHA-256 in public checksum file | Publish uploads unchanged candidate |
| `SHA256SUMS.txt` | Exactly the two public ZIPs and `release-set.json`; no unavailable NuGet files | Derived by `pack-release.ps1` | `release-candidates` and GitHub Release | Public download verification and recovery lock | SHA-256; the manifest digest transitively pins internal packages | Publish uploads this asset before any package push |
| `native-windows-x64-msvc`, `frozen-native` | Six native build inputs for contract tests; exact frozen SDK ZIP for packaging | Release retrieve job | Actions only, 7 days | Test/package jobs in the same run | Registered native SHA-512; no rebuild | Read-only Release workflow |
| `ports/domleaf/*`, `versions/baseline.json`, `versions/d-/domleaf.json` | Port recipe, native URL/hash and indexed Git tree | `register-native.ps1`, `vcpkg x-add-version`, operator commits | Git history | Git-based registry at `https://github.com/Rckov/Domleaf.git`; vcpkg | Semver, reachable baseline commit and port tree | Operator pushes authorized history; no workflow writes registry |
| Sources, workflows, tests, licenses, lockfiles and documentation | Development/maintenance inputs | Repository authors | Git | Contributors; automatic GitHub source archives | Tag/commit identity | Normal authorized Git push |

`release-candidates` contains exactly six files: four payloads plus the two metadata files. The public release contains exactly four assets. Public verification downloads the original internal candidates separately to compare repository-signed NuGet payloads. Neither publication nor recovery uploads a directory indiscriminately.

`dotnet-taskmgr-win-x64.zip` and `cpp-taskmgr-win-x64.zip` are no longer produced or uploaded: they are sample applications, not SDK installation inputs. Sample sources remain in Git and both samples still build in CI. Native PDBs/symbol packages are not shipped. ABI consumer tests, release tools, workflows and registry metadata stay in Git; the native ZIP contains no tests, Rust source, checkout, caches or build logs. ZIP staging uses explicit file lists or narrowly scoped C++/view source patterns. NuGet packing uses explicit runtime/generator/template items.

GitHub's automatic tag source ZIP/tarball is separate from these four assets and is not a ready SDK. It retains repository maintenance files; no `export-ignore` policy is needed for SDK packaging.

## Workflows and repository hygiene

| Workflow | Trigger / inputs | Responsibility / outputs | Permissions and side effects |
| --- | --- | --- | --- |
| `ci.yml` | PR to master, master push, manual | Metadata, Rust/.NET/ABI tests, both sample builds, signing/recovery tests, shared .NET package consumer | `contents: read`; no external writes |
| `native.yml` | Manual source ref | Rust tests/build/licenses once; frozen native candidate | `contents: read`; Actions artifact only |
| `release.yml` | Manual ref and exact successful `native_run_id` | Provenance/source equivalence and registry check; .NET/CMake contracts; six candidates; isolated .NET/C++ installation | `contents: read`, `actions: read`; Actions artifacts only |
| `publish.yml` | Manual master and exact successful `candidate_run_id` | Trusted-script preflight, recovery, NuGet/GitHub publication and public installation | Read-only identity/smoke; publish job alone adds `contents: write`, `id-token: write` |

These boundaries separate source compilation, checksum registration, candidate verification and privileged writes. Release does not repeat Native's Rust tests or CI's sample builds. CI uses `verify-dotnet.ps1` instead of a second inline consumer implementation. No path filters omit distribution inputs. CI may cancel superseded runs; publication uses a single concurrency group without cancellation. Consumers use fresh caches; caches never select release binaries.

Generated `target/`, `artifacts/`, nested `bin/`, `obj/`, `out/`, CMake/vcpkg outputs, test logs and Visual Studio state are ignored by repository rules. Source JSON, Markdown/YAML, manifests, lockfiles, registry metadata, shared presets, licenses and template configuration remain visible. Keep temporary feeds, registries, hives and audit tools in the workspace-level `docs/` outside Git, and remove them after verification. Local IDE state is retained, not treated as disposable build output.

## Binary compatibility

`domleaf.h` exposes C functions, fixed-width scalars, pointer/length views, opaque engine pointers and application-assigned IDs. Rust uses `extern "C"` and `repr(C)`; the supported platform uses the MSVC x64 calling convention.

Rust and external C++ tests independently check sizes and offsets: bytes/views 16, values 48, attributes 32, window options 56 and callbacks 144 bytes. Runtime checks enforce ABI 6.

Rust owns engines and error buffers; only `domleaf_free` and `domleaf_bytes_free` release them. The wrapper copies error text before freeing it through Rust. Callback text remains host-owned and Rust copies it before the next callback. C++ objects remain host allocations referenced by IDs, with retain/release callbacks. No STL/Rust collection, FILE or CRT allocation crosses the boundary for destruction by the other runtime.

Status-returning native exports catch unwinding panics. Allocation failure may terminate the process; it is not an exception transport contract. C++ callbacks are noexcept and catch application exceptions. Posted-action exceptions remain in C++, stop the loop and are rethrown after the native call returns. Consumer tests exercise repeated error allocation/free and this callback path.

Debug consumers use their Debug CRT; the native DLL uses Release CRT. The DLL imports Windows system libraries, UCRT and VCRUNTIME140.dll. Building the wrapper with the consumer compiler avoids shipping a C++ static library from a different toolset.

## Freeze, register, verify, publish

The native archive hash must exist before the port commit, and the registry commit must exist before the starter archive. Three release workflows make that ordering explicit; CI independently checks changes:

1. `native.yml` (**Native candidate**) builds/tests Rust once and uploads `native-candidate`.
2. The operator registers that archive's SHA-512, commits the port and versions database, then pins the registry commit in the starter.
3. `release.yml` (**Release**, input `native_run_id`) downloads the same frozen archive, validates its SHA-512, runs `pack-release.ps1` for NuGet/templates and verifies consumers. It uploads `release-candidates` and never publishes.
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

The release history must reach remote `origin` (`https://github.com/Rckov/Domleaf.git`), ultimately `refs/heads/master`, preserving the native source, port-tree and baseline commits as ancestors. A candidate branch may be pushed for Native/Release dispatch; merge it with normal/`--no-ff` history. Only after verification, create and push `refs/tags/v0.4.0` pointing at the exact Release candidate commit. Never move an existing release tag. No registry-specific branch or binary commit is needed; the Git registry reads the pinned baseline/tree, while DLL bytes come from the GitHub Release asset.

Native and Release candidates request 90-day retention; intermediate Release handoffs request seven days. Recovery uses the complete `release-candidates` artifact, not intermediate files. Operators must retain an exact verified copy before expiry if publication is unfinished. Repository retention settings must permit that period; see [GitHub artifact retention](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts).

The checked-in SHA-512 currently identifies a locally prepared candidate, not a public asset. Before first publication repeat native preparation and registration using an actual GitHub Native candidate run. Keep the successful Release artifact. If it expires and no complete verified copy remains, stop rather than rebuilding a version whose publication has started.

## Credentials and recovery

NuGet Trusted Publishing: owner `Rckov`, repository `Rckov/Domleaf`, workflow **publish.yml**, empty environment, scopes `Domleaf` and `Domleaf.Templates`. Update the previous release.yml policy before publishing. Only the publish job requests `contents: write` and `id-token: write`; artifact retrieval requires `actions: read`. No long-lived API key is stored.

Only the new manifest schema and exact six-file candidate layout are accepted; prepare a new candidate run after changing packaging. Do not retrofit files in an accepted or partially published set.

Publication preflights all existing packages/assets, creates a draft, and uploads the checksum inventory before any NuGet push. Published packages must pass `dotnet nuget verify --all`; exact ordinal ZIP names and uncompressed bytes must match, excluding only canonical root `.signature.p7s`. Repository signing changes the container, so whole-nupkg hashes are not compared with NuGet.org. GitHub assets must match whole-file SHA-256. Conflicts block publication.

After a partial push, upload failure or interrupted smoke, rerun **Publish verified release with the same candidate_run_id**, or rerun its failed jobs. It verifies existing components and performs only missing operations. No `--skip-duplicate`, rebuild or overwrite is used. Only an exact-name zero-byte GitHub `starter` asset in a draft may be deleted by ID and uploaded again; uploaded assets are never replaced.

If NuGet accepted a push but ingestion is not visible yet, wait and retry the same candidates. An ID/version match alone never proves identity. The draft becomes public only after both packages and all assets succeed. Git registry, NuGet and GitHub Releases are not an atomic transaction.

## Verification

`verify-cpp.ps1` extracts the packaged starter outside the checkout, removes PATH entries exposing cargo/rustc/rustup, redirects their homes, disables binary caches and creates fresh registry/download/install caches. Only the frozen native ZIP is seeded, and the real vcpkg helper still checks SHA-512. The repository ABI fixture is copied into the isolated workspace, separately from the SDK. Debug/Release builds run ABI and application tests and compare all installed/runtime DLLs. `-Public` removes that seed to exercise the real release URL.

`verify-dotnet.ps1` uses an isolated template hive and package cache, restores from a local feed, performs NativeAOT publish, compares the DLL with the native ZIP and starts the app. `Recovery.Tests.ps1` covers partial failures, lost responses, repeated completion, candidate/signature/content conflicts and an optional real signed package.

GitHub-hosted execution, OIDC and public URLs remain external gates until their workflows actually run. YAML validation alone does not establish release readiness.