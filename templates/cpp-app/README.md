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

`domleaf::Application app;` loads embedded `RCDATA` from this executable. Add pages, stylesheets and images to `views.rc` using their paths as unquoted resource identifiers, as the existing entries demonstrate. Win32 names ignore case; use uppercase for non-ASCII letters in resource identifiers and avoid spaces. Open a page with `app.show("memory:/Views/MainView.html")`; relative references resolve from that URI. The default loader decodes UTF-8 percent-encoded paths and ignores query strings and fragments.

The model and `WindowOptions` passed to `show` are optional. One application can open several windows; `close` closes one and `quit` ends the loop. Call these on the creating thread, or use `post` from a worker. Join producers before destroying the application.

For files, DLL resources or generated content, pass a custom `ResourceLoader` to the constructor. It receives each URI unchanged and replaces the default source. Call `domleaf::load_embedded_resource(uri)` inside it when embedded resources should remain available.