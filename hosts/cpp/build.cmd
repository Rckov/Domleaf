@echo off
setlocal
cd /d "%~dp0" || exit /b 1
msbuild DomleafCpp.vcxproj /p:Configuration=Release /p:Platform=x64
exit /b %errorlevel%
