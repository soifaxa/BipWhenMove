@echo off
cd /d "%~dp0"
cargo build --release
if errorlevel 1 exit /b 1
copy /Y "target\release\BipWhenMove.exe" "BipWhenMove.exe" >nul
echo Built %~dp0BipWhenMove.exe
