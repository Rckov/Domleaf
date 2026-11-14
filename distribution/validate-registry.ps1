[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$config = Get-Content templates/cpp-app/vcpkg-configuration.json -Raw | ConvertFrom-Json
$baseline = $config.registries[0].baseline
git cat-file -e "$baseline^{commit}"
git merge-base --is-ancestor $baseline HEAD
git diff --exit-code $baseline -- ports/domleaf
$database = git show "${baseline}:versions/d-/domleaf.json" | ConvertFrom-Json
$port = Get-Content ports/domleaf/vcpkg.json -Raw | ConvertFrom-Json
$entry = @($database.versions | Where-Object 'version-semver' -CEQ $port.'version-semver')
if ($entry.Count -ne 1) { throw 'Port version is not uniquely indexed.' }
$tree = git rev-parse "${baseline}:ports/domleaf"
if ($entry[0].'git-tree' -cne $tree) { throw 'Registry tree does not match the pinned port.' }
$native = Get-Content ports/domleaf/native-release.json -Raw | ConvertFrom-Json
if ($native.version -cne $port.'version-semver' -or $native.sha512 -cnotmatch '^[0-9a-f]{128}$' -or
    $native.dllSha256 -cnotmatch '^[0-9A-F]{64}$') { throw 'Invalid native checksum reference.' }
Write-Host "Registry baseline $baseline and port tree $tree are reachable and consistent."
