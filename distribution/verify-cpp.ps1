[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $NativeArchive,
    [Parameter(Mandatory)][string] $TemplateArchive,
    [Parameter(Mandatory)][string] $WorkDirectory,
    [switch] $Public
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$work = [IO.Path]::GetFullPath($WorkDirectory)
if (Test-Path $work) { throw "Use an empty consumer directory: $work" }
$nativeArchivePath = (Resolve-Path $NativeArchive).Path
Expand-Archive $TemplateArchive "$work/template"
Expand-Archive $NativeArchive "$work/native"
$template = (Get-ChildItem "$work/template" -Directory).FullName
$sdk = (Get-ChildItem "$work/native" -Directory).FullName
$null = New-Item -ItemType Directory "$work/abi-source"
Copy-Item "$PSScriptRoot/../tests/cpp-package/CMakeLists.txt", "$PSScriptRoot/../tests/cpp-package/main.cpp" "$work/abi-source"
if (!$Public) {
    $metadata = Get-Content "$sdk/domleaf-native.json" -Raw | ConvertFrom-Json
    $url = "https://github.com/Rckov/Domleaf/releases/download/v$($metadata.version)/$(Split-Path $nativeArchivePath -Leaf)"
    $cmake = Get-Content "$template/CMakeLists.txt" -Raw
    if (!$cmake.Contains($url)) { throw 'Template does not reference the candidate SDK.' }
    $cmake.Replace($url, $nativeArchivePath.Replace('\', '/')) | Set-Content "$template/CMakeLists.txt" -NoNewline
}
# Preserve C++ tools; remove every directory that exposes a Rust entry point.
$env:PATH = (($env:PATH -split ';') | Where-Object {
    $_ -and !(Test-Path (Join-Path $_ cargo.exe)) -and
    !(Test-Path (Join-Path $_ rustc.exe)) -and !(Test-Path (Join-Path $_ rustup.exe))
}) -join ';'
$env:CARGO_HOME = "$work/no-rust/cargo"
$env:RUSTUP_HOME = "$work/no-rust/rustup"
foreach ($tool in @('cargo', 'rustc', 'rustup')) {
    if (Get-Command $tool -ErrorAction SilentlyContinue) { throw "Rust tool remains available: $tool" }
}
Push-Location $template
try {
    foreach ($configuration in @('release', 'debug')) {
        cmake --preset $configuration
        cmake --build --preset $configuration
        $prefix = "$work/install-$configuration"
        cmake --install "$template/out/build/$configuration" --prefix $prefix
        $test = "$work/abi-$configuration"
        cmake -S "$work/abi-source" -B $test -G Ninja "-DCMAKE_BUILD_TYPE=$(if ($configuration -eq 'debug') { 'Debug' } else { 'Release' })" "-DCMAKE_PREFIX_PATH=$prefix"
        cmake --build $test
        ctest --test-dir $test --output-on-failure
        $nativeHash = (Get-FileHash "$sdk/bin/domleafnative.dll").Hash
        foreach ($dll in @("$prefix/bin/domleafnative.dll",
            "$template/out/build/$configuration/domleafnative.dll")) {
            if ((Get-FileHash $dll).Hash -cne $nativeHash) { throw "Native DLL mismatch: $dll" }
        }
        $process = Start-Process "$template/out/build/$configuration/DomleafApp.exe" -PassThru -WindowStyle Hidden
        try {
            Start-Sleep -Seconds 8
            $process.Refresh()
            if ($process.HasExited) { throw "C++ $configuration app exited: $($process.ExitCode)" }
        } finally { if (!$process.HasExited) { Stop-Process -Id $process.Id -Force } }
        Write-Host "$configuration ABI/runtime passed; DLL SHA256=$nativeHash"
    }
    if (Test-Path $env:CARGO_HOME) { throw 'Consumer unexpectedly created a Cargo home.' }
    if (Test-Path $env:RUSTUP_HOME) { throw 'Consumer unexpectedly created a Rustup home.' }
    Write-Host 'Fresh CMake consumers passed with no Rust tools available.'
} finally { Pop-Location }