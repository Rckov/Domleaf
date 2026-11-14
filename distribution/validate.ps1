[CmdletBinding()]
param(
    [string] $Tag
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

[xml] $props = Get-Content hosts/dotnet/Directory.Build.props -Raw
$version = [string] $props.Project.PropertyGroup.Version
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$port = Get-Content ports/domleaf/vcpkg.json -Raw | ConvertFrom-Json
$template = [xml] (Get-Content templates/dotnet-app/StarterApp.1.csproj -Raw)
$templateVersion = $template.SelectSingleNode('/Project/ItemGroup/PackageReference[@Include="Domleaf"]').Version
$distribution = Get-Content distribution/manifest.json -Raw | ConvertFrom-Json
$header = Get-Content native/include/domleaf.h -Raw
$abi = [regex]::Match($header, '#define DOMLEAF_ABI_VERSION ([0-9]+)u').Groups[1].Value

if ($version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    @($metadata.packages | Where-Object version -cne $version).Count -or
    $port.'version-semver' -cne $version -or
    $templateVersion -cne $version) {
    throw 'Cargo, .NET, vcpkg, and the .NET starter must use one MAJOR.MINOR.PATCH version.'
}
if ($Tag -and $Tag -cne "v$version") {
    throw "Expected tag v$version."
}
if ($distribution.schemaVersion -ne 1 -or $distribution.nativeTargets.Count -ne 1 -or
    [string] $distribution.nativeTargets[0].abiVersion -cne $abi) {
    throw 'Distribution metadata does not match the public native ABI.'
}
foreach ($component in $distribution.components) {
    if (-not (Test-Path -LiteralPath $component.project)) {
        throw "Distribution component '$($component.id)' points to a missing project."
    }
}

[pscustomobject]@{
    Version = $version
    NativeTarget = $distribution.nativeTargets[0]
}