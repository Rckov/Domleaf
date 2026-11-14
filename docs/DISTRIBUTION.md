# SDK distribution

Domleaf ships one Rust native core with language-specific bindings and templates. Version 0.4.0 supports Windows x64 with the MSVC ABI.

## Channels

| Component | Channel | Consumer entry point |
| --- | --- | --- |
| Native core | GitHub Releases | `domleaf-native-<version>-windows-x64-msvc.zip` |
| .NET SDK | NuGet.org | `Domleaf` |
| .NET starter | NuGet.org | `Domleaf.Templates` |
| C++ SDK | Domleaf vcpkg Git registry | `domleaf` port and `find_package(Domleaf CONFIG REQUIRED)` |
| C++ starter | GitHub Releases | `domleaf-cpp-template-<version>.zip` |

The release also contains .NET and C++ Task Manager sample archives, the two NuGet packages, and `SHA256SUMS.txt`. The vcpkg port is source-based and records an immutable Domleaf commit in a [versioned Git registry](https://learn.microsoft.com/en-us/vcpkg/produce/publish-to-a-git-registry). It produces separate Debug and Release C++ wrapper libraries. Both configurations use the same Release native DLL.

The native archive contains the DLL, import library, C header, license bundle, and `domleaf-native.json`. The metadata records the package version, C ABI version, Rust target, runtime identifier, operating system, architecture, compiler ABI, build configuration, and whether symbols are present. Version 0.4.0 does not publish native debug symbols.

## Compatibility

The public C ABI is version 6. `domleaf.h`, the Rust export, the .NET host, the C++ host, and `distribution/manifest.json` must agree on that value. The C++ host checks the loaded native library at runtime. The CMake package uses exact package-version compatibility so a consumer cannot silently resolve a different SDK version.

Domleaf currently supports only `x86_64-pc-windows-msvc` / `win-x64`. Linux, macOS, Windows ARM64, MinGW, UWP, and static CRT triplets are not published. Adding a language or native target requires a real component entry in `distribution/manifest.json` and corresponding build, package, and consumer-verification stages. Placeholder packages are not used.

## .NET consumer

Install an exact template version and create an application:

```powershell
dotnet new install Domleaf.Templates::0.4.0
dotnet new domleaf-app -n MyApp
dotnet publish .\MyApp\MyApp.csproj -c Release
```

The generated project references the same version of `Domleaf` and publishes `domleafnative.dll` next to the application.

## C++ consumer

Download and extract the template from the matching GitHub release:

```powershell
$version = '0.4.0'
$archive = "domleaf-cpp-template-$version.zip"
Invoke-WebRequest "https://github.com/Rckov/Domleaf/releases/download/v$version/$archive" -OutFile $archive
Expand-Archive $archive -DestinationPath .
Set-Location "domleaf-cpp-template-$version"
.\bootstrap-vcpkg.ps1
cmake --preset default
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

Run the commands in an x64 Native Tools PowerShell with Visual Studio Build Tools 2022 or later, the Desktop development with C++ workload, CMake 3.24 or later, Git, and Windows PowerShell 5.1 or later. The bootstrap script checks out the pinned vcpkg commit into `.vcpkg`; it does not use or modify a global vcpkg installation.

A custom CMake project uses the same manifest and registry configuration, then links the package target:

```cmake
find_package(Domleaf CONFIG REQUIRED)
target_link_libraries(MyApp PRIVATE Domleaf::Cpp)
```

Copy `$<TARGET_RUNTIME_DLLS:MyApp>` beside the executable, as the starter does.

## Release workflow

`.github/workflows/release.yml` implements these gates:

1. Validate the shared version, tag, distribution metadata, component paths, and C ABI.
2. Build the native Windows x64 artifact once.
3. Test Rust, .NET, and Debug/Release CMake consumers using that native artifact.
4. Package NuGet packages, native SDK, C++ starter, and samples; generate SHA-256 checksums.
5. Verify every checksum and build applications from the packaged .NET and C++ starters.
6. On a matching tag only, publish the two NuGet packages and create the GitHub release last.
7. Install the public packages and run post-publish .NET and C++ smoke tests.

`workflow_dispatch` runs through verification and skips all publishing jobs. It needs no publishing credential and is the required dry run before tagging.

The publish job checks that the GitHub release and both NuGet package versions do not already exist. It does not use `--skip-duplicate`. NuGet.org does not provide an atomic transaction across two packages, so a network failure after the first push can still leave a partial publication. In that case, do not reuse the version or rerun the whole publish job: publish only the missing, byte-identical package from the verified `release-candidates` artifact, then create the GitHub release from the same artifact set.

## Publisher setup

No long-lived publishing secret is required. Configure a [NuGet.org Trusted Publishing](https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing) policy with:

- owner or user: `Rckov`;
- repository owner: `Rckov`;
- repository: `Domleaf`;
- workflow file: `release.yml`;
- environment: empty;
- package scopes: `Domleaf` and `Domleaf.Templates`.

The publish job requests `id-token: write` only for the NuGet OIDC exchange and `contents: write` only for GitHub Release creation. Repository or organization policy must allow those requested [`GITHUB_TOKEN` permissions](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions). The retired Visual Studio Marketplace publisher is not used.

## Release operator

Prepare the release in this order:

1. Update the workspace version in `Cargo.toml`, the .NET version in `hosts/dotnet/Directory.Build.props`, the .NET starter reference, and `ports/domleaf/vcpkg.json`.
2. Synchronize the three workspace package versions in `Cargo.lock`.
3. Commit the source state, then set `REF` in `ports/domleaf/portfile.cmake` to that full commit SHA.
4. Commit the port and run:

   ```powershell
   vcpkg x-add-version domleaf --x-builtin-ports-root=ports --x-builtin-registry-versions-dir=versions
   ```

5. Commit `versions/baseline.json` and `versions/d-/domleaf.json`, then set the Domleaf registry baseline in `templates/cpp-app/vcpkg-configuration.json` to that full commit SHA.
6. Run the Release workflow manually from the release branch and require all jobs through `Verify release candidates` to pass. The publish and smoke jobs must be skipped in this run.
7. Merge the verified release commit to `master`, then create and push the matching annotated tag:

   ```powershell
   git tag -a v0.4.0 -m "Domleaf 0.4.0"
   git push origin master
   git push origin v0.4.0
   ```

8. Require the tag workflow to complete its publish and post-publish smoke jobs. Check that NuGet.org lists both exact versions and that the GitHub release contains every file named by `SHA256SUMS.txt`.

Do not create the tag before the dry run passes. Do not create a release manually before the workflow reaches its publish stage.