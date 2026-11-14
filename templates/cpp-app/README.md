# Domleaf C++ app

## Prerequisites

- Windows x64
- Visual Studio Build Tools 2022 or later with Desktop development with C++ and CMake tools for Windows
- CMake 3.24 or later, Git, and Windows PowerShell 5.1 or later

Open an x64 Native Tools PowerShell and run:

```powershell
.\bootstrap-vcpkg.ps1
cmake --preset default
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

The bootstrap script installs the pinned vcpkg revision into `.vcpkg`. The manifest installs Domleaf 0.4.0 from the versioned Domleaf registry. The executable and `domleafnative.dll` are written to `out/build/release`.