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

function Get-ReleasePayloadNames {
    param([string] $Version, [switch] $Public)
    "domleaf-native-$Version-windows-x64-msvc.zip"
    "domleaf-cpp-template-$Version.zip"
    if (!$Public) {
        "Domleaf.$Version.nupkg"
        "Domleaf.Templates.$Version.nupkg"
    }
}

function Get-ReleaseCandidates {
    param([string] $Directory, [switch] $Public)
    $identityPath = (Resolve-Path "$Directory/release-set.json").Path
    $identity = Get-Content $identityPath -Raw | ConvertFrom-Json
    if ($identity.schemaVersion -ne 1 -or $identity.version -cnotmatch '^\d+\.\d+\.\d+$' -or
        $identity.commit -cnotmatch '^[0-9a-f]{40}$' -or $identity.nativeRun -cnotmatch '^(local|[0-9]+)$') {
        throw 'Invalid release identity.'
    }
    $expected = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($name in Get-ReleasePayloadNames $identity.version) { $null = $expected.Add($name) }
    $hashes = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    foreach ($file in $identity.files) {
        if (!$expected.Remove($file.name) -or $file.sha256 -cnotmatch '^[0-9A-F]{64}$') {
            throw "Unexpected, duplicate, or invalid candidate: $($file.name)"
        }
        $hashes[$file.name] = $file.sha256
    }
    if ($expected.Count) { throw 'Missing candidate inventory entries.' }
    $hashes['release-set.json'] = (Get-FileHash $identityPath).Hash
    $checksums = @(
        foreach ($name in (@(Get-ReleasePayloadNames $identity.version -Public) + 'release-set.json' | Sort-Object)) {
            "$($hashes[$name])  $name"
        }
    )
    $actualChecksums = @(Get-Content "$Directory/SHA256SUMS.txt")
    if (($actualChecksums -join "`n") -cne ($checksums -join "`n")) { throw 'Public checksum inventory differs from release identity.' }
    $files = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    foreach ($name in (@(Get-ReleasePayloadNames $identity.version -Public:$Public) + 'release-set.json')) {
        $path = (Resolve-Path "$Directory/$name").Path
        if ((Get-FileHash $path).Hash -cne $hashes[$name]) { throw "Changed candidate: $name" }
        $files[$name] = $path
    }
    $files['SHA256SUMS.txt'] = (Resolve-Path "$Directory/SHA256SUMS.txt").Path
    if (@(Get-ChildItem $Directory -Force).Count -ne $files.Count) { throw 'Unlisted candidate files or directories.' }
    return $files
}

# The transport verifies signatures with the supported NuGet CLI before content comparison.
# The adapters also make partial failures testable without credentials or registry writes.
function Publish-ReleaseCandidates {
    param([string] $Directory, [hashtable] $Transport)
    $files = Get-ReleaseCandidates $Directory
    $identity = Get-Content $files['release-set.json'] -Raw | ConvertFrom-Json
    $assets = @(Get-ReleasePayloadNames $identity.version -Public) + 'release-set.json', 'SHA256SUMS.txt'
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
            if ($assets -cnotcontains $asset.name) { throw "Unverified release asset: $($asset.name)" }
        }
        foreach ($name in $assets) {
            $remote = & $Transport.GetAsset $identity $name
            if ($remote) {
                if ((Get-FileHash $remote).Hash -cne (Get-FileHash $files[$name]).Hash) {
                    throw "Existing release asset differs: $name"
                }
            } else { $missingAssets += $name }
        }
        if (!$existing.draft -and $missingAssets.Count) { throw 'A public release is missing verified assets.' }
    } else {
        $missingAssets = $assets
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
Export-ModuleMember -Function Assert-PackageContent, Get-ReleasePayloadNames, Get-ReleaseCandidates, Publish-ReleaseCandidates, Assert-ReleaseTag