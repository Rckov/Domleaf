[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Candidates,
    [Parameter(Mandatory)][string] $WorkDirectory
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$feed = (Resolve-Path $Candidates).Path
$work = [IO.Path]::GetFullPath($WorkDirectory)
if (Test-Path $work) { throw "Use an empty consumer directory: $work" }
$package = Get-ChildItem $feed -Filter 'Domleaf.Templates.*.nupkg'
$version = $package.BaseName.Substring('Domleaf.Templates.'.Length)
$env:NUGET_PACKAGES = "$work/packages"
dotnet new install $package.FullName --debug:custom-hive "$work/hive"
dotnet new domleaf-app -n Domleaf-Smoke -o "$work/app" --debug:custom-hive "$work/hive"
$config = "$work/NuGet.Config"
$escaped = [Security.SecurityElement]::Escape($feed)
@"
<configuration>
  <packageSources><clear /><add key="local" value="$escaped" /><add key="nuget.org" value="https://api.nuget.org/v3/index.json" /></packageSources>
  <packageSourceMapping><packageSource key="local"><package pattern="Domleaf" /></packageSource><packageSource key="nuget.org"><package pattern="*" /></packageSource></packageSourceMapping>
</configuration>
"@ | Set-Content $config
dotnet restore "$work/app/Domleaf-Smoke.csproj" --configfile $config
dotnet publish "$work/app/Domleaf-Smoke.csproj" -c Release --no-restore -o "$work/publish"
$nativeZip = Get-ChildItem $feed -Filter 'domleaf-native-*.zip'
Expand-Archive $nativeZip.FullName "$work/native"
$dll = Get-ChildItem "$work/native" -Filter domleafnative.dll -Recurse
$expected = (Get-FileHash $dll.FullName).Hash
foreach ($path in @("$work/packages/domleaf/$version/runtimes/win-x64/native/domleafnative.dll", "$work/publish/domleafnative.dll")) {
    if ((Get-FileHash $path).Hash -cne $expected) { throw "Native DLL mismatch: $path" }
}
$process = Start-Process "$work/publish/Domleaf-Smoke.exe" -PassThru -WindowStyle Hidden
try {
    Start-Sleep -Seconds 8
    $process.Refresh()
    if ($process.HasExited) { throw ".NET app exited: $($process.ExitCode)" }
} finally { if (!$process.HasExited) { Stop-Process -Id $process.Id -Force } }
Write-Host ".NET restore, NativeAOT publish, runtime passed; DLL SHA256=$expected"
