# Domleaf C++ app

Install Visual Studio 2022 or later with **Desktop development with C++**, the Windows SDK and **C++ CMake tools for Windows** (CMake 3.24+ and Ninja).

Open this folder in Visual Studio, select the `release` or `debug` preset, and build `DomleafApp`.

From an x64 Native Tools shell:

```powershell
cmake --preset release
cmake --build --preset release
.\out\build\release\DomleafApp.exe
```

For Debug, run `cmake --preset debug` and `cmake --build --preset debug`.

CMake FetchContent downloads the versioned native SDK with the SHA-256 recorded in `CMakeLists.txt` and compiles the C++ wrapper. Rust and a Domleaf source checkout are not required. The executable and `domleafnative.dll` are written to `out/build/release` or `out/build/debug`.

Both configurations use the same Release native DLL; the wrapper uses the matching dynamic MSVC CRT. Deployment machines need the Microsoft Visual C++ x64 Redistributable. Only Windows x64 with an MSVC-compatible compiler is supported.