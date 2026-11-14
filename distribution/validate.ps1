[CmdletBinding()]
param([string] $Tag)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
[xml] $props = Get-Content hosts/dotnet/Directory.Build.props -Raw
$version = [string] $props.Project.PropertyGroup.Version
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$template = [xml] (Get-Content templates/dotnet-app/StarterApp.1.csproj -Raw)
$templateVersion = $template.SelectSingleNode('/Project/ItemGroup/PackageReference[@Include="Domleaf"]').Version
$header = Get-Content native/include/domleaf.h -Raw
$abi = [regex]::Match($header, '#define DOMLEAF_ABI_VERSION ([0-9]+)u').Groups[1].Value

if ($version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    @($metadata.packages | Where-Object version -cne $version).Count -or $templateVersion -cne $version) {
    throw 'Cargo, .NET, and the .NET starter must use one MAJOR.MINOR.PATCH version.'
}
if ($Tag -and $Tag -cne "v$version") { throw "Expected tag v$version." }
if (!$abi) { throw 'Native ABI version is missing from domleaf.h.' }
[pscustomobject]@{ Version = $version; AbiVersion = [int] $abi }