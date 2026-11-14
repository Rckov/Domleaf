[CmdletBinding()]
param([Parameter(Mandatory)][string] $Archive)
$ErrorActionPreference = 'Stop'
$release = & "$PSScriptRoot/validate.ps1"
$name = "domleaf-native-$($release.Version)-$($release.NativeTarget.id).zip"
if ((Split-Path $Archive -Leaf) -cne $name) { throw "Expected $name." }
$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Archive))
try {
    $entry = $zip.GetEntry("$($name.Substring(0, $name.Length - 4))/domleaf-native.json")
    if (!$entry) { throw 'Native SDK metadata is missing.' }
    $reader = [IO.StreamReader]::new($entry.Open())
    try { $metadata = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
    if ($metadata.version -cne $release.Version -or $metadata.abiVersion -ne $release.NativeTarget.abiVersion -or
        $metadata.rustTarget -cne $release.NativeTarget.rustTarget -or $metadata.configuration -cne 'Release') {
        throw 'Native SDK version, target, configuration, or ABI mismatch.'
    }
} finally { $zip.Dispose() }
[ordered]@{
    version = $release.Version
    archive = $name
    sha512 = (Get-FileHash $Archive -Algorithm SHA512).Hash.ToLowerInvariant()
    dllSha256 = $metadata.dllSha256
} | ConvertTo-Json | Set-Content "$PSScriptRoot/../ports/domleaf/native-release.json"
Write-Host 'Commit the port, index its Git tree with vcpkg x-add-version, then commit the versions database and pin that commit in the template.'
