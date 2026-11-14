[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $NativeArchive,
    [Parameter(Mandatory)][string] $OutputDirectory,
    [Parameter(Mandatory)][string] $Commit,
    [Parameter(Mandatory)][string] $NativeRun
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Import-Module "$PSScriptRoot/Release.psm1" -Force
$release = & "$PSScriptRoot/validate.ps1"
$version = $release.Version
$registered = Get-Content ports/domleaf/native-release.json -Raw | ConvertFrom-Json
if ((Split-Path $NativeArchive -Leaf) -cne $registered.archive -or
    (Get-FileHash $NativeArchive -Algorithm SHA512).Hash -ine $registered.sha512) {
    throw 'Native archive differs from the registered candidate.'
}
if ($Commit -cnotmatch '^[0-9a-f]{40}$' -or $NativeRun -cnotmatch '^(local|[0-9]+)$') { throw 'Invalid candidate provenance.' }
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path $output) { throw "Candidate directory already exists: $output" }
$null = New-Item -ItemType Directory -Force $output
$stage = "$output-staging"
if (Test-Path $stage) { throw "Staging directory already exists: $stage" }
Expand-Archive $NativeArchive "$stage/native"
$sdk = Join-Path "$stage/native" ([IO.Path]::GetFileNameWithoutExtension($registered.archive))
$runtime = New-Item -ItemType Directory -Force target/release
Copy-Item "$sdk/bin/domleafnative.dll", "$sdk/licenses/THIRD-PARTY-LICENSES.txt" $runtime
dotnet pack hosts/dotnet/src/Domleaf/Domleaf.csproj -c Release -o $output
dotnet pack templates/dotnet-app/pack/Domleaf.Templates.csproj -c Release -o $output
Copy-Item $NativeArchive $output
$templateName = "domleaf-cpp-template-$version"
$template = (New-Item -ItemType Directory "$stage/$templateName").FullName
Copy-Item templates/cpp-app/.gitignore, templates/cpp-app/bootstrap-vcpkg.ps1,
    templates/cpp-app/CMakeLists.txt, templates/cpp-app/CMakePresets.json,
    templates/cpp-app/DomleafApp.ico, templates/cpp-app/main.cpp,
    templates/cpp-app/README.md, templates/cpp-app/views.rc,
    templates/cpp-app/vcpkg.json, templates/cpp-app/vcpkg-configuration.json $template
$null = New-Item -ItemType Directory "$template/Views"
Copy-Item templates/cpp-app/Views/*.html, templates/cpp-app/Views/*.css "$template/Views"
Compress-Archive -LiteralPath $template -DestinationPath "$output/$templateName.zip"
$files = @(
    foreach ($name in (Get-ReleasePayloadNames $version | Sort-Object)) {
        [ordered]@{ name = $name; sha256 = (Get-FileHash "$output/$name").Hash }
    }
)
[ordered]@{
    schemaVersion = 1
    version = $version
    commit = $Commit
    nativeRun = $NativeRun
    files = $files
} | ConvertTo-Json -Depth 4 | Set-Content "$output/release-set.json"
@(Get-ReleasePayloadNames $version -Public) + 'release-set.json' | Sort-Object | ForEach-Object {
    "$((Get-FileHash "$output/$_").Hash)  $_"
} | Set-Content "$output/SHA256SUMS.txt"
Get-ReleaseCandidates $output | Out-Null
Write-Host "Verified candidates: $output"