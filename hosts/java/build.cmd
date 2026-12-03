@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist out\classes\org\domleaf\*.class del /q out\classes\org\domleaf\*.class || exit /b 1
javac --release 25 -encoding UTF-8 -d out\classes src\org\domleaf\*.java || exit /b 1
jar --create --file out\domleaf.jar -C out\classes org/domleaf
exit /b %errorlevel%
