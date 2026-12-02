@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
cargo build -p domleaf-core --release --locked
exit /b %errorlevel%
