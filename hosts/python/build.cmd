@echo off
setlocal
cd /d "%~dp0" || exit /b 1
robocopy src\domleaf out\domleaf *.py /purge /njh /njs
if errorlevel 8 exit /b 1
python -m compileall -q out\domleaf
exit /b %errorlevel%
