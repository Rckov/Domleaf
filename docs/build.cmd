@echo off
dotnet publish "%~dp0handbook\Handbook.csproj" -c Release
exit /b %errorlevel%
