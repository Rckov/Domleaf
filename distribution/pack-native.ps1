[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $NativeDirectory,
    [Parameter(Mandatory)][string] $OutputDirectory
)
$ErrorActionPreference = 'Stop'
$release = & "$PSScriptRoot/validate.ps1"
$target = $release.NativeTarget
$name = "domleaf-native-$($release.Version)-$($target.id)"
$output = New-Item -ItemType Directory -Force $OutputDirectory
$archive = Join-Path $output "$name.zip"
if (Test-Path $archive) { throw "Frozen archive already exists: $archive" }
$stage = Join-Path $output $name
if (Test-Path $stage) { throw "Staging directory already exists: $stage" }
foreach ($directory in @('bin', 'lib', 'include', 'licenses', 'cpp/include/domleaf/detail', 'cpp/src')) {
    $null = New-Item -ItemType Directory -Force (Join-Path $stage $directory)
}
Copy-Item "$NativeDirectory/domleafnative.dll" "$stage/bin"
Copy-Item "$NativeDirectory/domleafnative.dll.lib" "$stage/lib"
Copy-Item "$NativeDirectory/THIRD-PARTY-LICENSES.txt" "$stage/licenses"
Copy-Item native/include/domleaf.h "$stage/include"
Copy-Item LICENSE, NOTICE $stage
Copy-Item hosts/cpp/CMakeLists.txt, hosts/cpp/DomleafConfig.cmake.in "$stage/cpp"
Copy-Item hosts/cpp/include/domleaf/*.hpp "$stage/cpp/include/domleaf"
Copy-Item hosts/cpp/include/domleaf/detail/*.hpp "$stage/cpp/include/domleaf/detail"
Copy-Item hosts/cpp/src/*.cpp "$stage/cpp/src"
[ordered]@{
    schemaVersion = 1
    component = 'domleaf-native'
    version = $release.Version
    abiVersion = $target.abiVersion
    rustTarget = $target.rustTarget
    runtimeIdentifier = $target.runtimeIdentifier
    operatingSystem = $target.operatingSystem
    architecture = $target.architecture
    abi = $target.abi
    configuration = 'Release'
    symbolsIncluded = $false
    dllSha256 = (Get-FileHash "$stage/bin/domleafnative.dll" -Algorithm SHA256).Hash
} | ConvertTo-Json | Set-Content "$stage/domleaf-native.json"
Compress-Archive -LiteralPath $stage -DestinationPath $archive
Get-Item $archive