@echo off
setlocal
cd /d "%~dp0" || exit /b 1
dotnet build src\Domleaf\Domleaf.csproj -c Release
exit /b %errorlevel%
