[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $NativeArchive,
    [Parameter(Mandatory)][string] $TemplateArchive,
    [Parameter(Mandatory)][string] $WorkDirectory
)
$ErrorActionPreference = 'Stop'
$work = [IO.Path]::GetFullPath($WorkDirectory)
if (Test-Path $work) { throw 'Download test directory must be empty.' }
$null = New-Item -ItemType Directory $work
$archiveName = Split-Path $NativeArchive -Leaf
$version = [regex]::Match($archiveName, '^domleaf-native-(\d+\.\d+\.\d+)-windows-x64-msvc.zip$').Groups[1].Value
$url = "https://github.com/Rckov/Domleaf/releases/download/v$version/$archiveName"
$PSNativeCommandUseErrorActionPreference = $false
foreach ($case in @('corrupt', 'missing')) {
    Expand-Archive $TemplateArchive "$work/$case"
    $template = (Get-ChildItem "$work/$case" -Directory).FullName
    $archive = "$work/$case.zip"
    if ($case -eq 'corrupt') { 'corrupted archive' | Set-Content $archive }
    $cmake = Get-Content "$template/CMakeLists.txt" -Raw
    if (!$cmake.Contains($url)) { throw 'Template does not reference the candidate SDK.' }
    $cmake.Replace($url, $archive.Replace('\', '/')) | Set-Content "$template/CMakeLists.txt" -NoNewline
    Push-Location $template
    try {
        $output = cmake --preset release 2>&1 | Out-String
        $expected = if ($case -eq 'corrupt') { 'does not match expected value' } else { 'does not exist|not found' }
        if ($LASTEXITCODE -eq 0 -or $output -notmatch $expected) {
            throw "CMake did not reject the $case SDK archive as expected:`n$output"
        }
    } finally { Pop-Location }
}
$global:LASTEXITCODE = 0
Write-Host 'PASS packaged CMake template: corrupted and missing SDK archives rejected.'