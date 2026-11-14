[CmdletBinding()]
param([Parameter(Mandatory)][string] $WorkDirectory, [string] $SignedPackage)
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot/../../distribution/Release.psm1" -Force
$work = [IO.Path]::GetFullPath($WorkDirectory)
if (Test-Path $work) { throw 'Test workspace must be empty.' }
$null = New-Item -ItemType Directory -Force "$work/candidates"
foreach ($id in @('Domleaf', 'Domleaf.Templates')) {
    $zip = [IO.Compression.ZipFile]::Open("$work/candidates/$id.0.4.0.nupkg", 'Create')
    try {
        $writer = [IO.StreamWriter]::new($zip.CreateEntry('content.txt').Open())
        try { $writer.Write("payload:$id") } finally { $writer.Dispose() }
    } finally { $zip.Dispose() }
}
foreach ($name in Get-ReleasePayloadNames '0.4.0' -Public) {
    'SDK or template' | Set-Content "$work/candidates/$name"
}
$inventory = @(
    foreach ($name in Get-ReleasePayloadNames '0.4.0') {
        [ordered]@{ name = $name; sha256 = (Get-FileHash "$work/candidates/$name").Hash }
    }
)
[ordered]@{
    schemaVersion = 1
    version = '0.4.0'
    commit = '0123456789012345678901234567890123456789'
    nativeRun = 'local'
    files = $inventory
} | ConvertTo-Json -Depth 4 | Set-Content "$work/candidates/release-set.json"
@(Get-ReleasePayloadNames '0.4.0' -Public) + 'release-set.json' | Sort-Object | ForEach-Object {
    "$((Get-FileHash "$work/candidates/$_").Hash)  $_"
} | Set-Content "$work/candidates/SHA256SUMS.txt"
$files = Get-ReleaseCandidates "$work/candidates"
$public = "$work/public"
$null = New-Item -ItemType Directory $public
foreach ($name in (@(Get-ReleasePayloadNames '0.4.0' -Public) + 'release-set.json', 'SHA256SUMS.txt')) {
    Copy-Item $files[$name] $public
}
$assets = Get-ReleaseCandidates $public -Public
if ($files.Count -ne 6 -or $assets.Count -ne 4) { throw 'Incorrect internal/public inventory.' }
# Internal packages are required for verification but must never become public assets.
Copy-Item $files['Domleaf.0.4.0.nupkg'] $public
$rejected = $false
try { Get-ReleaseCandidates $public -Public | Out-Null } catch { $rejected = $true }
if (!$rejected) { throw 'A NuGet package was accepted in public assets.' }
Remove-Item "$public/Domleaf.0.4.0.nupkg"
Write-Host 'PASS internal candidates and public assets have exact, distinct inventories.'

foreach ($failure in @('after-draft', 'second-package', 'after-push', 'asset', 'after-asset', 'finalize', 'after-finalize', 'none')) {
    $state = @{ release = $null; packages = @{}; assets = @{}; pushes = 0; signatures = 0; fail = $failure }
    $transport = @{
        GetRelease = { param($identity) return $state.release }
        GetPackage = { param($id, $version) return $state.packages[$id] }
        VerifySignature = { param($path) $state.signatures++ }
        PushPackage = {
            param($path)
            if ($state.fail -eq 'second-package' -and $state.pushes -eq 1) { $state.fail = ''; throw 'Injected second package failure.' }
            $id = if ([IO.Path]::GetFileName($path).StartsWith('Domleaf.Templates.')) { 'Domleaf.Templates' } else { 'Domleaf' }
            $state.packages[$id] = $path
            $state.pushes++
            if ($state.fail -eq 'after-push') { $state.fail = ''; throw 'Injected lost push response.' }
        }
        CreateDraft = {
            param($identity)
            $state.release = @{ draft = $true; assets = @() }
            if ($state.fail -eq 'after-draft') { $state.fail = ''; throw 'Injected lost draft response.' }
        }
        GetAsset = { param($identity, $name) return $state.assets[$name] }
        UploadAsset = {
            param($identity, $path)
            $name = Split-Path $path -Leaf
            if ($state.fail -eq 'asset' -and $name -ne 'SHA256SUMS.txt') { $state.fail = ''; throw 'Injected asset failure.' }
            if ($name.EndsWith('.nupkg')) { throw 'NuGet package uploaded as a release asset.' }
            $state.assets[$name] = $path
            $state.release.assets = @($state.assets.Keys | ForEach-Object { [pscustomobject]@{ name = $_ } })
            if ($state.fail -eq 'after-asset') { $state.fail = ''; throw 'Injected lost asset response.' }
        }
        PublishRelease = {
            param($identity)
            if ($state.fail -eq 'finalize') { $state.fail = ''; throw 'Injected finalize failure.' }
            $state.release.draft = $false
            if ($state.fail -eq 'after-finalize') { $state.fail = ''; throw 'Injected lost completion response.' }
        }
    }
    $failed = $false
    try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $failed = $true }
    if (($failure -ne 'none') -ne $failed) { throw "Unexpected first attempt: $failure" }
    Publish-ReleaseCandidates "$work/candidates" $transport
    Publish-ReleaseCandidates "$work/candidates" $transport
    if ($state.pushes -ne 2 -or $state.release.draft -or $state.assets.Count -ne $assets.Count -or $state.signatures -lt 2) {
        throw "Unsafe recovery: $failure"
    }
    Write-Host "PASS recovery $failure; two total pushes; signatures checked; repeated completion is read-only."
}
# Changed payload and invalid signatures must stop before any publication operation.
$bad = "$work/tampered.nupkg"
Copy-Item $files['Domleaf.0.4.0.nupkg'] $bad
$zip = [IO.Compression.ZipFile]::Open($bad, 'Update')
try {
    $zip.GetEntry('content.txt').Delete()
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('content.txt').Open())
    try { $writer.Write('tampered') } finally { $writer.Dispose() }
} finally { $zip.Dispose() }
$state.packages['Domleaf'] = $bad
$rejected = $false
try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'Content mismatch was not rejected.' }
$state.packages['Domleaf'] = $files['Domleaf.0.4.0.nupkg']
$transport.VerifySignature = { throw 'Signature rejected by transport.' }
$rejected = $false
try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'Signature failure was not rejected.' }
Write-Host 'PASS content and signature conflicts block all writes.'

$transport.VerifySignature = { param($path) $state.signatures++ }
$manifest = "$work/other-SHA256SUMS.txt"
'different candidates' | Set-Content $manifest
$state.assets['SHA256SUMS.txt'] = $manifest
$rejected = $false
try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'Changed candidate set was not rejected.' }
Write-Host 'PASS a different candidate manifest cannot resume the release.'

$state.assets['SHA256SUMS.txt'] = $files['SHA256SUMS.txt']
$state.release.assets = @([pscustomobject]@{ name = 'Domleaf-native-0.4.0-windows-x64-msvc.zip' })
$rejected = $false
try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'An extra case-variant asset was accepted.' }
Write-Host 'PASS unverified case-variant assets block publication.'

# Mutating internal package hashes changes the public manifest digest, locking recovery.
$changed = "$work/changed"
$null = New-Item -ItemType Directory $changed
foreach ($path in $files.Values) { Copy-Item $path $changed }
$identity = Get-Content "$changed/release-set.json" -Raw | ConvertFrom-Json
$identity.files[0].sha256 = '0' * 64
$identity | ConvertTo-Json -Depth 4 | Set-Content "$changed/release-set.json"
$rejected = $false
try { Get-ReleaseCandidates $changed | Out-Null } catch { $rejected = $true }
if (!$rejected) { throw 'Changed internal inventory was accepted with the old public checksum file.' }
# A fully rehashed set still cannot replace the set locked in an existing draft.
Copy-Item $bad "$changed/Domleaf.0.4.0.nupkg" -Force
foreach ($entry in $identity.files) { $entry.sha256 = (Get-FileHash "$changed/$($entry.name)").Hash }
$identity | ConvertTo-Json -Depth 4 | Set-Content "$changed/release-set.json"
@(Get-ReleasePayloadNames '0.4.0' -Public) + 'release-set.json' | Sort-Object | ForEach-Object {
    "$((Get-FileHash "$changed/$_").Hash)  $_"
} | Set-Content "$changed/SHA256SUMS.txt"
Get-ReleaseCandidates $changed | Out-Null
$state.packages = @{}
$state.release = @{ draft = $true; assets = @([pscustomobject]@{ name = 'SHA256SUMS.txt' }) }
$state.assets = @{ 'SHA256SUMS.txt' = $files['SHA256SUMS.txt'] }
$rejected = $false
try { Publish-ReleaseCandidates $changed $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'Rehashed internal package replaced the locked candidate set.' }
Write-Host 'PASS internal package identity remains locked by the public checksum inventory.'

if ($SignedPackage) {
    dotnet nuget verify $SignedPackage --all
    if ($LASTEXITCODE -ne 0) { throw 'Real signed fixture failed NuGet verification.' }
    $unsigned = "$work/unsigned.nupkg"
    Copy-Item $SignedPackage $unsigned
    $zip = [IO.Compression.ZipFile]::Open($unsigned, 'Update')
    try {
        $signature = $zip.GetEntry('.signature.p7s')
        if (!$signature) { throw 'Fixture has no repository signature.' }
        $signature.Delete()
    } finally { $zip.Dispose() }
    Assert-PackageContent $unsigned $SignedPackage
    $zip = [IO.Compression.ZipFile]::Open($unsigned, 'Update')
    try {
        $entry = $zip.Entries | Where-Object { $_.FullName -cmatch '[a-z]' -and !$_.FullName.EndsWith('/') } | Select-Object -First 1
        $name = $entry.FullName
        $stream = $entry.Open()
        $copy = [IO.MemoryStream]::new()
        try { $stream.CopyTo($copy) } finally { $stream.Dispose() }
        $entry.Delete()
        $renamed = $zip.CreateEntry($name.ToUpperInvariant()).Open()
        try { $copy.Position = 0; $copy.CopyTo($renamed) } finally { $copy.Dispose(); $renamed.Dispose() }
    } finally { $zip.Dispose() }
    $rejected = $false
    try { Assert-PackageContent $unsigned $SignedPackage } catch { $rejected = $true }
    if (!$rejected) { throw 'Case-only package entry change was accepted.' }
    Write-Host 'PASS real signed/unsigned payload equality; case-only content conflict rejected.'
}