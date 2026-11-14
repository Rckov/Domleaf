[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $NativeDirectory,
    [Parameter(Mandatory)][string] $OutputDirectory
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
[xml] $props = Get-Content hosts/dotnet/Directory.Build.props -Raw
$version = [string] $props.Project.PropertyGroup.Version
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$templateProject = [xml] (Get-Content templates/dotnet-app/StarterApp.1.csproj -Raw)
$templateVersion = $templateProject.SelectSingleNode('/Project/ItemGroup/PackageReference[@Include="Domleaf"]').Version
$abi = [regex]::Match((Get-Content native/include/domleaf.h -Raw), '#define DOMLEAF_ABI_VERSION ([0-9]+)u').Groups[1].Value
if ($version -notmatch '^\d+\.\d+\.\d+$' -or !$abi -or
    @($metadata.packages | Where-Object version -cne $version).Count -or $templateVersion -cne $version) {
    throw 'Cargo, .NET and the template must use the same version; the native ABI must be defined.'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$stage = "$output-staging"
if ((Test-Path $output) -or (Test-Path $stage)) { throw 'Use new candidate and staging directories.' }
$null = New-Item -ItemType Directory -Force $output

$nativeName = "domleaf-native-$version-windows-x64-msvc"
$sdk = "$stage/$nativeName"
foreach ($directory in @('bin', 'lib', 'include', 'licenses', 'cpp/include/domleaf/detail', 'cpp/src')) {
    $null = New-Item -ItemType Directory -Force "$sdk/$directory"
}
Copy-Item "$NativeDirectory/domleafnative.dll" "$sdk/bin"
Copy-Item "$NativeDirectory/domleafnative.dll.lib" "$sdk/lib"
Copy-Item "$NativeDirectory/THIRD-PARTY-LICENSES.txt" "$sdk/licenses"
Copy-Item native/include/domleaf.h "$sdk/include"
Copy-Item LICENSE, NOTICE $sdk
Copy-Item hosts/cpp/CMakeLists.txt, hosts/cpp/DomleafConfig.cmake.in "$sdk/cpp"
Copy-Item hosts/cpp/include/domleaf/*.hpp "$sdk/cpp/include/domleaf"
Copy-Item hosts/cpp/include/domleaf/detail/*.hpp "$sdk/cpp/include/domleaf/detail"
Copy-Item hosts/cpp/src/*.cpp "$sdk/cpp/src"
[ordered]@{
    schemaVersion = 1
    component = 'domleaf-native'
    version = $version
    abiVersion = [int] $abi
    rustTarget = 'x86_64-pc-windows-msvc'
    runtimeIdentifier = 'win-x64'
    operatingSystem = 'windows'
    architecture = 'x64'
    abi = 'msvc'
    configuration = 'Release'
    symbolsIncluded = $false
    dllSha256 = (Get-FileHash "$sdk/bin/domleafnative.dll").Hash
} | ConvertTo-Json | Set-Content "$sdk/domleaf-native.json"
Compress-Archive -LiteralPath $sdk -DestinationPath "$output/$nativeName.zip"

$runtime = New-Item -ItemType Directory -Force target/release
Copy-Item "$sdk/bin/domleafnative.dll", "$sdk/licenses/THIRD-PARTY-LICENSES.txt" $runtime
dotnet pack hosts/dotnet/src/Domleaf/Domleaf.csproj -c Release -o $output
dotnet pack templates/dotnet-app/pack/Domleaf.Templates.csproj -c Release -o $output

$templateName = "domleaf-cpp-template-$version"
$template = (New-Item -ItemType Directory "$stage/$templateName").FullName
Copy-Item templates/cpp-app/.gitignore, templates/cpp-app/CMakePresets.json,
    templates/cpp-app/DomleafApp.ico, templates/cpp-app/main.cpp,
    templates/cpp-app/README.md, templates/cpp-app/views.rc $template
$cmake = Get-Content templates/cpp-app/CMakeLists.txt.in -Raw
$cmake.Replace('@DOMLEAF_VERSION@', $version).Replace('@DOMLEAF_SDK_SHA256@',
    (Get-FileHash "$output/$nativeName.zip").Hash) | Set-Content "$template/CMakeLists.txt" -NoNewline
$null = New-Item -ItemType Directory "$template/Views"
Copy-Item templates/cpp-app/Views/*.html, templates/cpp-app/Views/*.css "$template/Views"
Compress-Archive -LiteralPath $template -DestinationPath "$output/$templateName.zip"
$demoName = "domleaf-cpp-demo-$version-windows-x64"
$demo = (New-Item -ItemType Directory "$stage/cpp-demo").FullName
Copy-Item samples/cpp-taskmrg/bin/Release/x64/Taskmgr.exe,
    samples/cpp-taskmrg/bin/Release/x64/Taskmgr.ico,
    "$sdk/bin/domleafnative.dll", "$sdk/licenses/THIRD-PARTY-LICENSES.txt",
    LICENSE, NOTICE $demo
Compress-Archive -LiteralPath $demo -DestinationPath "$output/$demoName.zip"
@("$nativeName.zip", "$templateName.zip", "$demoName.zip") | Sort-Object | ForEach-Object {
    "$((Get-FileHash "$output/$_").Hash)  $_"
} | Set-Content "$output/SHA256SUMS.txt"
Write-Host "Packages: $output"