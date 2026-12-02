#requires -Version 7.3
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

Push-Location "$PSScriptRoot/.."
try {
    & ./src/build.cmd
    & ./native/build.cmd
    & ./hosts/cpp/build.cmd
    & ./hosts/dotnet/build.cmd
    & ./docs/build.cmd

    $stage = [IO.Directory]::CreateTempSubdirectory('domleaf-release-')
    try {
        # Install the DLL and import library already built by the C++ host script.
        $cppBin = (Resolve-Path hosts/cpp/bin/Release/x64).Path
        cmake -S hosts/cpp -B "$stage/cmake" -G 'Visual Studio 18 2026' -A x64 `
            "-DCMAKE_RUNTIME_OUTPUT_DIRECTORY_RELEASE=$cppBin" "-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY_RELEASE=$cppBin"
        cmake --install "$stage/cmake" --config Release --prefix "$stage/cpp"
        dotnet pack hosts/dotnet/src/Domleaf/Domleaf.csproj -c Release --no-build -o "$stage/dotnet"

        Copy-Item target/release/Domleaf.dll target/Domleaf.dll -Force
        Compress-Archive "$stage/cpp/*" target/Domleaf.Host.Cpp.zip -Force
        Compress-Archive "$stage/dotnet/*.nupkg" target/Domleaf.Host.Dotnet.zip -Force
        $publish = 'docs/handbook/bin/Release/net11.0-windows/win-x64/publish'
        Compress-Archive "$publish/Domleaf.Handbook.exe", "$publish/Domleaf.dll" target/Handbook.zip -Force
    }
    finally {
        if ($stage.Parent.FullName -eq [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\', '/') -and
            $stage.Name.StartsWith('domleaf-release-')) {
            Remove-Item -LiteralPath $stage.FullName -Recurse -Force
        }
    }
}
finally {
    Pop-Location
}