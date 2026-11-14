Set-StrictMode -Version Latest

function Assert-PackageContent {
    param([string] $Candidate, [string] $Published)
    $left = [IO.Compression.ZipFile]::OpenRead($Candidate)
    $right = [IO.Compression.ZipFile]::OpenRead($Published)
    try {
        $contents = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
        foreach ($entry in $left.Entries) {
            if ($entry.FullName -ceq '.signature.p7s') { continue }
            if ($contents.ContainsKey($entry.FullName)) { throw 'Duplicate candidate ZIP entry.' }
            $stream = $entry.Open()
            try { $contents[$entry.FullName] = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
            finally { $stream.Dispose() }
        }
        $seen = [Collections.Generic.Dictionary[string,bool]]::new([StringComparer]::Ordinal)
        foreach ($entry in $right.Entries) {
            if ($entry.FullName -ceq '.signature.p7s') { continue }
            if ($seen.ContainsKey($entry.FullName) -or !$contents.ContainsKey($entry.FullName)) { throw "Unexpected published entry: $($entry.FullName)" }
            $seen[$entry.FullName] = $true
            $stream = $entry.Open()
            try { $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
            finally { $stream.Dispose() }
            if ($hash -cne $contents[$entry.FullName]) { throw "Published package content differs: $($entry.FullName)" }
        }
        if ($seen.Count -ne $contents.Count) { throw 'Published package entries are missing.' }
    } finally { $left.Dispose(); $right.Dispose() }
}

function Get-ReleaseCandidates {
    param([string] $Directory)
    $files = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($line in Get-Content "$Directory/SHA256SUMS.txt") {
        if ($line -notmatch '^([0-9A-Fa-f]{64})  ([A-Za-z0-9._-]+)$') { throw 'Invalid candidate checksum line.' }
        $hash = $Matches[1]
        $name = $Matches[2]
        if (!$names.Add($name) -or (Get-FileHash "$Directory/$name").Hash -ine $hash) {
            throw "Duplicate or changed candidate: $name"
        }
        $files[$name] = (Resolve-Path "$Directory/$name").Path
    }
    $actual = @(Get-ChildItem $Directory -File)
    if ($actual.Count -ne $files.Count + 1) { throw 'Unlisted candidate files.' }
    if (!$files.ContainsKey('release-set.json')) { throw 'Missing release identity.' }
    $identity = Get-Content $files['release-set.json'] -Raw | ConvertFrom-Json
    foreach ($id in @('Domleaf', 'Domleaf.Templates')) {
        if (!$files.ContainsKey("$id.$($identity.version).nupkg")) { throw "Missing $id candidate." }
    }
    $files['SHA256SUMS.txt'] = (Resolve-Path "$Directory/SHA256SUMS.txt").Path
    return $files
}

# The transport verifies signatures with the supported NuGet CLI before content comparison.
# The adapters also make partial failures testable without credentials or registry writes.
function Publish-ReleaseCandidates {
    param([string] $Directory, [hashtable] $Transport)
    $files = Get-ReleaseCandidates $Directory
    $identity = Get-Content $files['release-set.json'] -Raw | ConvertFrom-Json
    $existing = & $Transport.GetRelease $identity
    $missingPackages = @()
    foreach ($id in @('Domleaf', 'Domleaf.Templates')) {
        $name = "$id.$($identity.version).nupkg"
        $published = & $Transport.GetPackage $id $identity.version
        if ($published) {
            & $Transport.VerifySignature $published
            Assert-PackageContent $files[$name] $published
        } else { $missingPackages += $files[$name] }
    }
    $missingAssets = @()
    if ($existing) {
        foreach ($asset in $existing.assets) {
            if (!$files.ContainsKey($asset.name)) { throw "Unverified release asset: $($asset.name)" }
        }
        foreach ($name in $files.Keys) {
            $remote = & $Transport.GetAsset $identity $name
            if ($remote) {
                if ((Get-FileHash $remote).Hash -cne (Get-FileHash $files[$name]).Hash) {
                    throw "Existing release asset differs: $name"
                }
            } else { $missingAssets += $name }
        }
        if (!$existing.draft -and $missingAssets.Count) { throw 'A public release is missing verified assets.' }
    } else {
        $missingAssets = @($files.Keys)
    }
    if (!$existing) { & $Transport.CreateDraft $identity }
    # This manifest pins the entire set before the first non-transactional package push.
    if ($missingAssets -contains 'SHA256SUMS.txt') {
        & $Transport.UploadAsset $identity $files['SHA256SUMS.txt']
    }
    foreach ($package in $missingPackages) { & $Transport.PushPackage $package }
    foreach ($name in $missingAssets) {
        if ($name -ne 'SHA256SUMS.txt') { & $Transport.UploadAsset $identity $files[$name] }
    }
    if (!$existing -or $existing.draft) { & $Transport.PublishRelease $identity }
}
function Assert-ReleaseTag {
    param($Identity)
    $tag = gh api "repos/$env:GH_REPO/git/ref/tags/v$($Identity.version)" | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read remote release tag.' }
    $target = $tag.object
    while ($target.type -ceq 'tag') {
        $tag = gh api "repos/$env:GH_REPO/git/tags/$($target.sha)" | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0) { throw 'Could not resolve remote annotated tag.' }
        $target = $tag.object
    }
    if ($target.type -cne 'commit' -or $target.sha -cne $Identity.commit) {
        throw 'Remote tag must point to the verified candidate commit.'
    }
}
Export-ModuleMember -Function Assert-PackageContent, Get-ReleaseCandidates, Publish-ReleaseCandidates, Assert-ReleaseTag
