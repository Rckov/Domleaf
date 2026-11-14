# Domleaf C++ app

## Prerequisites

- Windows x64
- Visual Studio Build Tools 2022 or later with Desktop development with C++ and CMake tools for Windows
- CMake 3.24 or later, Ninja, Git, and Windows PowerShell 5.1 or later
- Current Microsoft Visual C++ x64 Redistributable on deployment machines

Open an x64 Native Tools PowerShell and run:

```powershell
.\bootstrap-vcpkg.ps1
cmake --preset default
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

The bootstrap script installs the pinned vcpkg revision into `.vcpkg`. The manifest installs Domleaf 0.4.0 from the versioned Domleaf registry. The executable and `domleafnative.dll` are written to `out/build/release`.

The port downloads the versioned native SDK with a pinned SHA-512 and compiles only the C++ wrapper. Rust, Cargo and a Domleaf source checkout are not required. Missing or mismatched archives fail installation without a source-build fallback.

For Debug, run `cmake --preset debug` and `cmake --build --preset debug`. Both configurations use the same Release Rust DLL; the wrapper uses the matching consumer CRT. MinGW, ARM64, UWP and static CRT are not supported.
