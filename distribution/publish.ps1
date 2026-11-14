[CmdletBinding()]
param([Parameter(Mandatory)][string] $Candidates, [Parameter(Mandatory)][string] $WorkDirectory)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Import-Module "$PSScriptRoot/Release.psm1" -Force
$candidateRoot = (Resolve-Path $Candidates).Path.TrimEnd([IO.Path]::DirectorySeparatorChar)
$workPath = [IO.Path]::GetFullPath($WorkDirectory).TrimEnd([IO.Path]::DirectorySeparatorChar)
if ($workPath.Equals($candidateRoot, [StringComparison]::OrdinalIgnoreCase) -or
    $workPath.StartsWith("$candidateRoot$([IO.Path]::DirectorySeparatorChar)", [StringComparison]::OrdinalIgnoreCase) -or
    (Test-Path $workPath)) { throw 'Download workspace must be fresh and outside the candidate directory.' }
$null = New-Item -ItemType Directory $workPath
$work = (Resolve-Path $WorkDirectory).Path
$transport = @{
    GetPackage = {
        param($id, $version)
        $name = "$($id.ToLowerInvariant()).$version.nupkg"
        $response = Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$($id.ToLowerInvariant())/$version/$name" -SkipHttpErrorCheck
        if ($response.StatusCode -eq 404) { return $null }
        if ($response.StatusCode -ne 200) { throw "NuGet returned HTTP $($response.StatusCode)." }
        $path = Join-Path $work $name
        [IO.File]::WriteAllBytes($path, $response.Content)
        return $path
    }
    VerifySignature = {
        param($path)
        dotnet nuget verify $path --all | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Published NuGet signature verification failed.' }
    }
    PushPackage = {
        param($path)
        dotnet nuget push $path --source https://api.nuget.org/v3/index.json --api-key $env:NUGET_API_KEY | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'NuGet push failed; resume this same candidate run after ingestion.' }
    }
    GetRelease = {
        param($identity)
        $headers = @{ Authorization = "Bearer $env:GH_TOKEN"; Accept = 'application/vnd.github+json' }
        $matches = @()
        $page = 1
        do {
            $items = Invoke-RestMethod "https://api.github.com/repos/$env:GH_REPO/releases?per_page=100&page=$page" -Headers $headers
            $matches += @($items | Where-Object tag_name -CEQ "v$($identity.version)")
            $page++
        } while (@($items).Count -eq 100)
        if ($matches.Count -gt 1) { throw 'Multiple releases refer to the same tag.' }
        if ($matches.Count) { return $matches[0] }
        return $null
    }
    CreateDraft = {
        param($identity)
        gh release create "v$($identity.version)" --draft --verify-tag --target $identity.commit --title "Domleaf v$($identity.version)" --notes "Verified SDK release $($identity.version)." | Out-Host
    }
    GetAsset = {
        param($identity, $name)
        $release = & $transport.GetRelease $identity
        $asset = @($release.assets | Where-Object name -CEQ $name)
        if (!$asset.Count) { return $null }
        if ($asset.Count -ne 1) { throw "Duplicate asset: $name" }
        if ($release.draft -and $asset[0].state -ceq 'starter' -and $asset[0].size -eq 0) { return $null }
        if ($asset[0].state -ne 'uploaded') { throw "Incomplete asset: $name" }
        $directory = Join-Path $work 'assets'
        $null = New-Item -ItemType Directory -Force $directory
        gh release download "v$($identity.version)" --pattern $name --dir $directory --clobber | Out-Host
        return Join-Path $directory $name
    }
    UploadAsset = {
        param($identity, $path)
        $release = & $transport.GetRelease $identity
        $name = Split-Path $path -Leaf
        $asset = @($release.assets | Where-Object name -CEQ $name)
        if ($asset.Count) {
            if ($asset.Count -ne 1 -or !$release.draft -or $asset[0].state -cne 'starter' -or $asset[0].size -ne 0) {
                throw "Refusing to replace release asset: $name"
            }
            gh api --method DELETE "repos/$env:GH_REPO/releases/assets/$($asset[0].id)" | Out-Host
        }
        gh release upload "v$($identity.version)" $path | Out-Host
    }
    PublishRelease = {
        param($identity)
        gh release edit "v$($identity.version)" --draft=false | Out-Host
    }
}
$identity = Get-Content "$Candidates/release-set.json" -Raw | ConvertFrom-Json
Assert-ReleaseTag $identity
Publish-ReleaseCandidates $Candidates $transport
