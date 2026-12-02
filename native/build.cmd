@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
cargo build -p domleaf-native --release --locked
exit /b %errorlevel%
