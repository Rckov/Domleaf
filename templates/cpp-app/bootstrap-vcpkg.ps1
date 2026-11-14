[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$repository = 'https://github.com/microsoft/vcpkg.git'
$commit = '4702e381dbbd9b54d3f7e1eb565cd8981c1814cd'
$directory = Join-Path $PSScriptRoot '.vcpkg'
$executable = Join-Path $directory 'vcpkg.exe'

if (Test-Path -LiteralPath $directory) {
    if (-not (Test-Path -LiteralPath (Join-Path $directory '.git'))) {
        throw "The existing .vcpkg directory is not a Git checkout."
    }

    $currentCommit = (& git -C $directory rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or $currentCommit -ne $commit) {
        throw "The existing .vcpkg checkout is not at the pinned commit $commit."
    }
} else {
    & git clone --filter=blob:none --no-checkout $repository $directory
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to clone vcpkg."
    }

    & git -C $directory checkout --detach $commit
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to check out vcpkg commit $commit."
    }
}

if (-not (Test-Path -LiteralPath $executable)) {
    & (Join-Path $directory 'bootstrap-vcpkg.bat') -disableMetrics
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to bootstrap vcpkg."
    }
}

Write-Host "vcpkg is ready at $executable"