[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $VcpkgRoot,
    [Parameter(Mandatory)][string] $Archive,
    [Parameter(Mandatory)][string] $WorkDirectory
)
$ErrorActionPreference = 'Stop'
$work = [IO.Path]::GetFullPath($WorkDirectory)
if (Test-Path $work) { throw 'Download test directory must be empty.' }
$null = New-Item -ItemType Directory $work
$metadata = Get-Content "$PSScriptRoot/../../ports/domleaf/native-release.json" -Raw | ConvertFrom-Json
$helper = (Resolve-Path "$VcpkgRoot/scripts/cmake/vcpkg_download_distfile.cmake").Path.Replace('\', '/')
$downloads = $work.Replace('\', '/')
@"
include("$helper")
set(DOWNLOADS "$downloads")
set(_VCPKG_NO_DOWNLOADS ON)
z_vcpkg_download_distfile(archive URLS "https://github.com/Rckov/Domleaf/releases/download/v$($metadata.version)/$($metadata.archive)" FILENAME "$($metadata.archive)" SHA512 "$($metadata.sha512)")
"@ | Set-Content "$work/check.cmake"
$primary = Join-Path $work $metadata.archive
Copy-Item $Archive $primary
cmake -P "$work/check.cmake"
if ($LASTEXITCODE -ne 0) { throw 'Correct frozen archive was rejected.' }
$extensionIndex = $metadata.archive.IndexOf('.')
$stem = $metadata.archive.Substring(0, $extensionIndex)
$extension = $metadata.archive.Substring($extensionIndex)
$hashed = Join-Path $work "$stem-$($metadata.sha512.Substring(0, 8))$extension"
'corrupted archive' | Set-Content $primary
Copy-Item $primary $hashed
$PSNativeCommandUseErrorActionPreference = $false
$output = cmake -P "$work/check.cmake" 2>&1 | Out-String
if ($LASTEXITCODE -eq 0 -or $output -notmatch 'unexpected hash') { throw 'Corrupted archive did not fail checksum verification.' }
Remove-Item -LiteralPath $primary, $hashed
$output = cmake -P "$work/check.cmake" 2>&1 | Out-String
if ($LASTEXITCODE -eq 0 -or $output -notmatch 'does not exist') { throw 'Missing archive was not rejected.' }
$global:LASTEXITCODE = 0
Write-Host 'PASS real vcpkg download helper: exact archive accepted; corruption and missing archive rejected.'
