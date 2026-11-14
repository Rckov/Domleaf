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
'{"version":"0.4.0","commit":"test-commit"}' | Set-Content "$work/candidates/release-set.json"
'SDK' | Set-Content "$work/candidates/sdk.zip"
Get-ChildItem "$work/candidates" -File | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash $_.FullName).Hash)  $($_.Name)"
} | Set-Content "$work/candidates/SHA256SUMS.txt"
$files = Get-ReleaseCandidates "$work/candidates"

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
            $state.assets[$name] = $path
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
    if ($state.pushes -ne 2 -or $state.release.draft -or $state.assets.Count -ne $files.Count -or $state.signatures -lt 2) {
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
$state.release.assets = @([pscustomobject]@{ name = 'SDK.zip' })
$rejected = $false
try { Publish-ReleaseCandidates "$work/candidates" $transport } catch { $rejected = $true }
if (!$rejected -or $state.pushes -ne 2) { throw 'An extra case-variant asset was accepted.' }
Write-Host 'PASS unverified case-variant assets block publication.'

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
